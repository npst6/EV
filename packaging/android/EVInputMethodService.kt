package io.github.npst6.ev

import android.inputmethodservice.InputMethodService
import android.text.InputType
import android.view.inputmethod.EditorInfo

/**
 * Native C-ABI bridge loaded from `libadapter_mobile.so` (`vietime_mobile.h`).
 * Zero INTERNET permission, zero telemetry, 256 KiB hard RAM ceiling.
 */
object EVNativeBridge {
    init {
        System.loadLibrary("adapter_mobile")
    }

    external fun nativeNew(platform: Int, method: Int, modernTone: Int): Long
    external fun nativeFree(handle: Long)
    external fun nativeFieldChanged(handle: Long, isPassword: Boolean): Long
    external fun nativeOnTap(handle: Long, keyKind: Int, unicodeScalar: Int, timestampMs: Long): TapAction
}

data class TapAction(
    val kind: Int, // 0=NoOp, 1=PassThrough, 2=SetComposing, 3=Commit, 4=IosDelta, 5=FinishComposing
    val text: String?
)

/**
 * Production Android InputMethodService wired to `adapter-mobile`.
 * Uses `InputConnection.setComposingText` / `commitText` (zero blind backspace hacks)
 * and automatically yields on all password input variations.
 */
class EVInputMethodService : InputMethodService() {
    private var handle: Long = 0L

    override fun onCreate() {
        super.onCreate()
        handle = EVNativeBridge.nativeNew(platform = 0, method = 0, modernTone = 1)
    }

    override fun onDestroy() {
        if (handle != 0L) {
            EVNativeBridge.nativeFree(handle)
            handle = 0L
        }
        super.onDestroy()
    }

    override fun onStartInput(attribute: EditorInfo?, restarting: Boolean) {
        super.onStartInput(attribute, restarting)
        if (handle == 0L) return
        val variation = (attribute?.inputType ?: 0) and InputType.TYPE_MASK_VARIATION
        val isPassword = variation == InputType.TYPE_TEXT_VARIATION_PASSWORD ||
            variation == InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD ||
            variation == InputType.TYPE_TEXT_VARIATION_WEB_PASSWORD ||
            variation == InputType.TYPE_NUMBER_VARIATION_PASSWORD
        EVNativeBridge.nativeFieldChanged(handle, isPassword)
    }

    fun handleSoftKey(keyKind: Int, codePoint: Int) {
        val ic = currentInputConnection ?: return
        if (handle == 0L) return
        val act = EVNativeBridge.nativeOnTap(handle, keyKind, codePoint, System.currentTimeMillis())
        when (act.kind) {
            1 -> { // PassThrough
                when (keyKind) {
                    1 -> ic.deleteSurroundingText(1, 0)
                    2 -> ic.commitText(" ", 1)
                    3 -> ic.commitText("\n", 1)
                    else -> if (codePoint > 0) ic.commitText(String(Character.toChars(codePoint)), 1)
                }
            }
            2 -> act.text?.let { ic.setComposingText(it, 1) }
            3 -> act.text?.let { ic.commitText(it, 1) }
            5 -> ic.finishComposingText()
        }
    }
}
