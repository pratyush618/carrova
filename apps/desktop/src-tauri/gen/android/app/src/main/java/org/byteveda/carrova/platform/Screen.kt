package org.byteveda.carrova.platform

import android.app.KeyguardManager
import android.content.Context

/** Lock screen glue for `carrova-platform` (android/capture.rs). */
object Screen {
    /** Whether the keyguard shows; Rust reads any failure as "unknown", treated as locked. */
    @JvmStatic
    fun isLocked(context: Context): Boolean =
        context.getSystemService(KeyguardManager::class.java).isKeyguardLocked
}
