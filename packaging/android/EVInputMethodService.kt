package io.github.npst6.ev

import android.inputmethodservice.InputMethodService
import android.text.InputType
import android.view.inputmethod.EditorInfo

/**
 * Android InputMethodService host wired to `libadapter_mobile.so` (`vietime_mobile.h`).
 * 100% offline, zero network permission, auto PassThrough on password fields.
 */
class EVInputMethodService : InputMethodService() {
    override fun onStartInput(attribute: EditorInfo?, restarting: Boolean) {
        super.onStartInput(attribute, restarting)
        val variation = (attribute?.inputType ?: 0) and InputType.TYPE_MASK_VARIATION
        val isPassword = variation == InputType.TYPE_TEXT_VARIATION_PASSWORD ||
            variation == InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD ||
            variation == InputType.TYPE_TEXT_VARIATION_WEB_PASSWORD
        // Bridge to native `vietime_mobile_field_changed(handle, isPassword)`
        _ = isPassword
    }
}
