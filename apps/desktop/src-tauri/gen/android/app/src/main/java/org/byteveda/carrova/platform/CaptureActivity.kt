package org.byteveda.carrova.platform

import android.media.projection.MediaProjectionManager
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.result.contract.ActivityResultContracts

/**
 * Shows Android's screen-capture consent for [Capture.start] and hands the answer over. It exists
 * because the glue gets a Context, not the running activity the consent screen needs.
 */
class CaptureActivity : ComponentActivity() {
    private val ask = registerForActivityResult(ActivityResultContracts.StartActivityForResult()) { result ->
        Capture.deliver(if (result.resultCode == RESULT_OK) result.data else null)
        finish()
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (savedInstanceState == null) {
            ask.launch(getSystemService(MediaProjectionManager::class.java).createScreenCaptureIntent())
        }
    }

    override fun onDestroy() {
        super.onDestroy()
        // Closed without an answer counts as refused; a rotation recreates it and the answer comes later.
        if (!isChangingConfigurations) Capture.deliver(null)
    }
}
