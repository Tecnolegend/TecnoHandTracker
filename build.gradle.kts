buildscript {
    dependencies {
        // AGP 9 has Kotlin built in; this selects the compiler version it uses.
        classpath(libs.kotlin.gradle.plugin)
    }
}

plugins {
    alias(libs.plugins.android.application) apply false
}
