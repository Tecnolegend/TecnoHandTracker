import com.android.build.api.artifact.SingleArtifact
import com.android.build.api.instrumentation.AsmClassVisitorFactory
import com.android.build.api.instrumentation.ClassContext
import com.android.build.api.instrumentation.ClassData
import com.android.build.api.instrumentation.InstrumentationParameters
import com.android.build.api.instrumentation.InstrumentationScope
import javax.inject.Inject
import org.objectweb.asm.ClassVisitor
import org.objectweb.asm.MethodVisitor
import org.objectweb.asm.Opcodes

plugins {
    alias(libs.plugins.android.application)
}

val pinnedNdk = "28.2.13676358"

// Phone builds are arm64 only. CI passes -Pabis=x86_64 for the emulator.
val requestedAbis = providers.gradleProperty("abis").orElse("arm64-v8a").map { it.split(",") }

android {
    namespace = "com.tecnolegend.tecnohandtracker"
    compileSdk = 37
    buildToolsVersion = "36.0.0"
    ndkVersion = pinnedNdk

    defaultConfig {
        applicationId = "com.tecnolegend.tecnohandtracker"
        minSdk = 30
        targetSdk = 37
        versionCode = 11
        versionName = "0.1.10"
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
        ndk { abiFilters += requestedAbis.get() }
    }

    buildFeatures { aidl = true }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    lint {
        warningsAsErrors = false
        error += "NewApi"
        abortOnError = true
        textReport = true
    }
}

dependencies {
    implementation(libs.androidx.appcompat)
    implementation(libs.androidx.camera.camera2)
    implementation(libs.androidx.camera.lifecycle)
    implementation(libs.androidx.core)
    implementation(libs.androidx.games.activity)
    implementation(libs.androidx.lifecycle.service)
    implementation(libs.mediapipe.vision) {
        // Usage statistics and the network permission they bring. See NoTelemetry.
        exclude(group = "com.google.android.datatransport")
        // Downloads models from Google Play. Ours is in the APK.
        exclude(group = "com.google.android.play")
        // A 22 MB language model runtime that hand tracking does not use.
        exclude(group = "com.google.ai.edge.litertlm")
    }

    androidTestImplementation(libs.androidx.test.runner)
    androidTestImplementation(libs.androidx.test.junit)
    androidTestImplementation(libs.androidx.test.uiautomator)
}

/** Builds both Rust libraries with cargo-ndk. Always optimized: debug egui is too slow to judge. */
@CacheableTask
abstract class CargoNdkBuild @Inject constructor(private val exec: ExecOperations) : DefaultTask() {
    @get:InputFiles
    @get:PathSensitive(PathSensitivity.RELATIVE)
    abstract val sources: ConfigurableFileCollection

    @get:Internal
    abstract val workspace: DirectoryProperty

    @get:Internal
    abstract val ndkDir: DirectoryProperty

    @get:Input
    abstract val ndkVersion: Property<String>

    @get:Input
    abstract val abis: ListProperty<String>

    @get:Input
    abstract val minSdk: Property<Int>

    @get:OutputDirectory
    abstract val output: DirectoryProperty

    @TaskAction
    fun build() {
        val out = output.get().asFile
        out.deleteRecursively()
        out.mkdirs()
        exec.exec {
            workingDir = workspace.get().asFile
            environment("ANDROID_NDK_HOME", ndkDir.get().asFile.path)
            commandLine(
                buildList {
                    addAll(listOf("cargo", "ndk", "--platform", minSdk.get().toString()))
                    abis.get().forEach { addAll(listOf("--target", it)) }
                    addAll(listOf("--output-dir", out.path))
                    addAll(listOf("build", "--release", "--locked", "-p", "tht-jni", "-p", "tht-ui"))
                },
            )
        }
    }
}

/**
 * MediaPipe reports usage statistics to Google and has no switch for it. This makes its factory
 * return the logger that does nothing, which MediaPipe also contains.
 */
abstract class NoTelemetry : AsmClassVisitorFactory<InstrumentationParameters.None> {
    override fun isInstrumentable(classData: ClassData) = classData.className == FACTORY

    override fun createClassVisitor(classContext: ClassContext, nextClassVisitor: ClassVisitor): ClassVisitor =
        object : ClassVisitor(Opcodes.ASM9, nextClassVisitor) {
            override fun visitMethod(
                access: Int,
                name: String,
                descriptor: String,
                signature: String?,
                exceptions: Array<out String>?,
            ): MethodVisitor = object : MethodVisitor(
                Opcodes.ASM9,
                super.visitMethod(access, name, descriptor, signature, exceptions),
            ) {
                override fun visitMethodInsn(op: Int, owner: String, method: String, desc: String, isInterface: Boolean) =
                    super.visitMethodInsn(
                        op,
                        owner.replace("TasksStatsProtoLogger", "TasksStatsDummyLogger"),
                        method,
                        desc.replace("TasksStatsProtoLogger", "TasksStatsDummyLogger"),
                        isInterface,
                    )
            }
        }

    private companion object {
        const val FACTORY = "com.google.mediapipe.tasks.core.logging.TasksStatsLoggerFactory"
    }
}

/** Only these permissions, whatever a dependency asks for. Above all, no network access. */
abstract class CheckManifest : DefaultTask() {
    @get:InputFile
    @get:PathSensitive(PathSensitivity.NONE)
    abstract val manifest: RegularFileProperty

    @get:Input
    abstract val allowed: SetProperty<String>

    @get:OutputFile
    abstract val report: RegularFileProperty

    @TaskAction
    fun check() {
        val text = manifest.get().asFile.readText()
        val permissions = Regex("""<uses-permission[^>]*android:name="([^"]+)"""")
            .findAll(text).map { it.groupValues[1] }.toList()
        val unexpected = permissions - allowed.get()
        if (unexpected.isNotEmpty()) throw GradleException("Unexpected permissions: $unexpected")
        report.get().asFile.writeText(permissions.joinToString("\n", postfix = "\n"))
    }
}

val rustDir = rootProject.layout.projectDirectory.dir("rust")

val cargoNdkBuild = tasks.register<CargoNdkBuild>("cargoNdkBuild") {
    sources.from(
        fileTree(rustDir) { exclude("target/**") },
        rootProject.file("rust-toolchain.toml"),
    )
    workspace = rustDir
    ndkDir = androidComponents.sdkComponents.ndkDirectory
    ndkVersion = pinnedNdk
    abis = requestedAbis
    minSdk = 30
}

androidComponents.onVariants { variant ->
    variant.instrumentation.transformClassesWith(NoTelemetry::class.java, InstrumentationScope.ALL) {}
    variant.sources.jniLibs?.addGeneratedSourceDirectory(cargoNdkBuild, CargoNdkBuild::output)

    val name = variant.name.replaceFirstChar(Char::uppercase)
    val check = tasks.register<CheckManifest>("check${name}Permissions") {
        manifest = variant.artifacts.get(SingleArtifact.MERGED_MANIFEST)
        allowed = setOf(
            "android.permission.CAMERA",
            "android.permission.FOREGROUND_SERVICE",
            "android.permission.FOREGROUND_SERVICE_CAMERA",
            "android.permission.POST_NOTIFICATIONS",
            // Private to this app, added by androidx.core.
            "com.tecnolegend.tecnohandtracker.DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION",
        )
        report = layout.buildDirectory.file("reports/permissions-${variant.name}.txt")
    }
    tasks.matching { it.name == "assemble$name" || it.name == "check" }.configureEach { dependsOn(check) }
}
