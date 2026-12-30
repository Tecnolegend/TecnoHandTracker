import com.android.build.api.artifact.SingleArtifact
import java.util.Properties
import javax.inject.Inject

plugins {
    alias(libs.plugins.android.application)
}

val pinnedNdk = "28.2.13676358"

// Phone builds are arm64 only. CI passes -Pabis=x86_64 for the emulator.
val requestedAbis = providers.gradleProperty("abis").orElse("arm64-v8a").map { it.split(",") }

// The release key stays outside the repository. Without this file the release APK is built unsigned.
val releaseKey = rootProject.file("keystore.properties").takeIf { it.exists() }
    ?.let { file -> Properties().apply { file.inputStream().use(::load) } }

android {
    namespace = "com.tecnolegend.tecnohandtracker"
    compileSdk = 37
    buildToolsVersion = "36.0.0"
    ndkVersion = pinnedNdk

    defaultConfig {
        applicationId = "com.tecnolegend.tecnohandtracker"
        minSdk = 30
        targetSdk = 37
        versionCode = 31
        versionName = "0.7.2-beta"
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
        ndk { abiFilters += requestedAbis.get() }
    }

    signingConfigs {
        releaseKey?.let { key ->
            create("release") {
                storeFile = file(key.getProperty("storeFile"))
                storePassword = key.getProperty("storePassword")
                keyAlias = key.getProperty("keyAlias")
                keyPassword = key.getProperty("keyPassword")
            }
        }
    }

    buildTypes {
        release { signingConfig = signingConfigs.findByName("release") }
    }

    buildFeatures { aidl = true }

    packaging {
        // Parts of LiteRT that only its Kotlin interface and the GPU need.
        jniLibs.excludes += setOf("**/liblitert_jni.so", "**/libLiteRtClGlAccelerator.so")
    }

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
    // Only its libLiteRt.so, opened by rust/analyzer. None of its Kotlin is called.
    implementation(libs.litert) { isTransitive = false }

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
