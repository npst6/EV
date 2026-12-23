package io.github.npst6.ev

import android.inputmethodservice.InputMethodService
import android.text.InputType
import android.view.View
import android.view.inputmethod.EditorInfo
import android.widget.Button
import android.widget.LinearLayout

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
    val kind: Int,
    val text: String?
)

/**
 * Production Android InputMethodService with programmatic QWERTY keyboard UI
 * wired to `libadapter_mobile.so` (`InputConnection.setComposingText` / `commitText`).
 */
class EVInputMethodService : InputMethodService() {
    private var handle: Long = 0L
    private var shifted: Boolean = false

    private val rows = listOf(
        listOf("q", "w", "e", "r", "t", "y", "u", "i", "o", "p"),
        listOf("a", "s", "d", "f", "g", "h", "j", "k", "l"),
        listOf("⇧", "z", "x", "c", "v", "b", "n", "m", "⌫"),
        listOf("EV · Tiếng Việt", "⏎")
    )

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

    override fun onCreateInputView(): View {
        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(8, 12, 8, 12)
        }
        for (row in rows) {
            val rowLayout = LinearLayout(this).apply {
                orientation = LinearLayout.HORIZONTAL
            }
            for (label in row) {
                val btn = Button(this).apply {
                    text = label
                    isAllCaps = false
                    layoutParams = LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f)
                    setOnClickListener { onKeyLabelClicked(label) }
                }
                rowLayout.addView(btn)
            }
            root.addView(rowLayout)
        }
        return root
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

    private fun onKeyLabelClicked(label: String) {
        when (label) {
            "⇧" -> shifted = !shifted
            "⌫" -> handleSoftKey(keyKind = 1, codePoint = 0)
            "EV · Tiếng Việt" -> handleSoftKey(keyKind = 2, codePoint = ' '.code)
            "⏎" -> handleSoftKey(keyKind = 3, codePoint = '\n'.code)
            else -> {
                val ch = if (shifted) label.uppercase() else label
                shifted = false
                handleSoftKey(keyKind = 0, codePoint = ch.codePointAt(0))
            }
        }
    }

    fun handleSoftKey(keyKind: Int, codePoint: Int) {
        val ic = currentInputConnection ?: return
        if (handle == 0L) return
        val act = EVNativeBridge.nativeOnTap(handle, keyKind, codePoint, System.currentTimeMillis())
        when (act.kind) {
            1 -> {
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
