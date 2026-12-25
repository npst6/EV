package io.github.npst6.ev

import android.content.res.Configuration
import android.graphics.Color
import android.inputmethodservice.InputMethodService
import android.text.InputType
import android.view.HapticFeedbackConstants
import android.view.View
import android.view.inputmethod.EditorInfo
import android.widget.Button
import android.widget.LinearLayout

object EnViNativeBridge {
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
class EnViInputMethodService : InputMethodService() {
    private var handle: Long = 0L
    private var shifted: Boolean = false
    private var symbolMode: Boolean = false
    private var vietnameseEnabled: Boolean = true
    private val letterButtons = mutableListOf<Button>()

    private val alphaRows = listOf(
        listOf("q", "w", "e", "r", "t", "y", "u", "i", "o", "p"),
        listOf("a", "s", "d", "f", "g", "h", "j", "k", "l"),
        listOf("⇧", "z", "x", "c", "v", "b", "n", "m", "⌫"),
        listOf("123", "V", "EnVi · Tiếng Việt", ".", "⏎")
    )
    private val symbolRows = listOf(
        listOf("1", "2", "3", "4", "5", "6", "7", "8", "9", "0"),
        listOf("-", "/", ":", ";", "(", ")", "@", "&", "\"", "?"),
        listOf("ABC", ".", ",", "!", "'", "+", "=", "_", "⌫"),
        listOf("ABC", "V", "EnVi · Tiếng Việt", ".", "⏎")
    )

    override fun onCreate() {
        super.onCreate()
        handle = EnViNativeBridge.nativeNew(platform = 0, method = 0, modernTone = 1)
    }

    override fun onDestroy() {
        if (handle != 0L) {
            EnViNativeBridge.nativeFree(handle)
            handle = 0L
        }
        super.onDestroy()
    }

    override fun onCreateInputView(): View {
        letterButtons.clear()
        val isDark = (resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES
        val bgColor = if (isDark) Color.rgb(28, 28, 30) else Color.rgb(229, 229, 234)
        val keyBg = if (isDark) Color.rgb(58, 58, 60) else Color.WHITE
        val keyFg = if (isDark) Color.WHITE else Color.rgb(28, 28, 30)

        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(bgColor)
            setPadding(8, 12, 8, 12)
        }
        val activeRows = if (symbolMode) symbolRows else alphaRows
        for (row in activeRows) {
            val rowLayout = LinearLayout(this).apply {
                orientation = LinearLayout.HORIZONTAL
            }
            for (label in row) {
                val btn = Button(this).apply {
                    text = label
                    isAllCaps = false
                    setBackgroundColor(keyBg)
                    setTextColor(keyFg)
                    layoutParams = LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f).apply {
                        setMargins(4, 4, 4, 4)
                    }
                    setOnClickListener {
                        performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP)
                        onKeyLabelClicked(text.toString())
                    }
                }
                if (label.length == 1 && label[0].isLetter()) {
                    letterButtons.add(btn)
                }
                rowLayout.addView(btn)
            }
            root.addView(rowLayout)
        }
        return root
    }

    private fun syncLetterCaps() {
        for (btn in letterButtons) {
            val cur = btn.text.toString()
            btn.text = if (shifted) cur.uppercase() else cur.lowercase()
        }
    }

    override fun onStartInput(attribute: EditorInfo?, restarting: Boolean) {
        super.onStartInput(attribute, restarting)
        if (handle == 0L) return
        val inputType = attribute?.inputType ?: 0
        val cls = inputType and InputType.TYPE_MASK_CLASS
        val variation = inputType and InputType.TYPE_MASK_VARIATION
        val isPassword = when (cls) {
            InputType.TYPE_CLASS_TEXT -> variation == InputType.TYPE_TEXT_VARIATION_PASSWORD ||
                variation == InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD ||
                variation == InputType.TYPE_TEXT_VARIATION_WEB_PASSWORD
            InputType.TYPE_CLASS_NUMBER -> variation == InputType.TYPE_NUMBER_VARIATION_PASSWORD
            else -> false
        }
        val pkg = attribute?.packageName?.lowercase().orEmpty()
        val isRemoteDesktopApp = listOf(
            "remotedesktop",
            "rustdesk",
            "flutter_hbb",
            "anydesk",
            "teamviewer",
            "microsoft.rdc",
            "realvnc",
            "parsec",
            "limelight",
            "splashtop",
            "todesk",
            "sunlogin",
        ).any { pkg.contains(it) }
        EnViNativeBridge.nativeFieldChanged(handle, isPassword || isRemoteDesktopApp)
    }

    private fun onKeyLabelClicked(label: String) {
        when (label) {
            "⇧" -> {
                shifted = !shifted
                syncLetterCaps()
            }
            "123" -> {
                symbolMode = true
                setInputView(onCreateInputView())
            }
            "ABC" -> {
                symbolMode = false
                setInputView(onCreateInputView())
            }
            "V", "E" -> {
                vietnameseEnabled = !vietnameseEnabled
                if (handle != 0L) {
                    EnViNativeBridge.nativeFieldChanged(handle, !vietnameseEnabled)
                }
                setInputView(onCreateInputView())
            }
            "⌫" -> handleSoftKey(keyKind = 1, codePoint = 0)
            "EnVi · Tiếng Việt" -> handleSoftKey(keyKind = 2, codePoint = ' '.code)
            "⏎" -> handleSoftKey(keyKind = 3, codePoint = '\n'.code)
            else -> {
                val ch = if (shifted) label.uppercase() else label.lowercase()
                if (shifted) {
                    shifted = false
                    syncLetterCaps()
                }
                handleSoftKey(keyKind = 0, codePoint = ch.codePointAt(0))
            }
        }
    }

    fun handleSoftKey(keyKind: Int, codePoint: Int) {
        val ic = currentInputConnection ?: return
        if (handle == 0L) return
        val act = EnViNativeBridge.nativeOnTap(handle, keyKind, codePoint, System.currentTimeMillis())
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
