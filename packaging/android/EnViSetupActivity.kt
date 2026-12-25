// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
package io.github.npst6.ev

import android.app.Activity
import android.app.AlertDialog
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.provider.Settings
import android.view.inputmethod.InputMethodManager
import android.widget.Button
import android.widget.LinearLayout
import android.widget.TextView
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL
import kotlin.concurrent.thread

/**
 * 1-Tap Android Onboarding & Auto-Update Activity for EnVi Keyboard.
 *
 * Android OS security requires the user to confirm enabling a third-party IME once;
 * this activity guides the user in 2 taps directly into system settings & input picker,
 * and checks GitHub Releases for newer EnVi versions automatically.
 */
class EnViSetupActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(48, 72, 48, 48)
        }

        val title = TextView(this).apply {
            text = "EnVi — Bàn phím Tiếng Việt (Rust)"
            textSize = 22f
        }
        val desc = TextView(this).apply {
            text = "100% offline, không quảng cáo. Kích hoạt trong 2 chạm để dùng ngay trên toàn hệ thống:"
            setPadding(0, 16, 0, 32)
        }

        val btnEnable = Button(this).apply {
            text = "Bước 1: Bật bàn phím EnVi trong Cài đặt"
            setOnClickListener {
                startActivity(Intent(Settings.ACTION_INPUT_METHOD_SETTINGS))
            }
        }
        val btnSelect = Button(this).apply {
            text = "Bước 2: Chọn EnVi làm bàn phím mặc định"
            setOnClickListener {
                val imm = getSystemService(INPUT_METHOD_SERVICE) as InputMethodManager
                imm.showInputMethodPicker()
            }
        }
        val btnUpdate = Button(this).apply {
            text = "Kiểm tra cập nhật (Auto-Update)"
            setOnClickListener { checkForUpdates(silent = false) }
        }

        root.addView(title)
        root.addView(desc)
        root.addView(btnEnable)
        root.addView(btnSelect)
        root.addView(btnUpdate)
        setContentView(root)

        // Automatic background update check on launch (read-only GitHub Releases API, zero telemetry)
        checkForUpdates(silent = true)
    }

    private fun checkForUpdates(silent: Boolean) {
        thread {
            try {
                val conn = URL("https://api.github.com/repos/npst6/VnKey/releases/latest")
                    .openConnection() as HttpURLConnection
                conn.connectTimeout = 6000
                conn.readTimeout = 6000
                conn.setRequestProperty("User-Agent", "EnVi-Android-Updater")
                val body = conn.inputStream.bufferedReader().readText()
                val tag = JSONObject(body).optString("tag_name", "")
                val current = "v" + packageManager.getPackageInfo(packageName, 0).versionName
                if (tag.isNotEmpty() && tag != current) {
                    runOnUiThread {
                        AlertDialog.Builder(this)
                            .setTitle("Đã có EnVi $tag")
                            .setMessage("Phiên bản hiện tại: $current. Tải và cài bản mới ngay?")
                            .setPositiveButton("Cập nhật ngay") { _, _ ->
                                startActivity(
                                    Intent(
                                        Intent.ACTION_VIEW,
                                        Uri.parse("https://github.com/npst6/VnKey/releases/latest")
                                    )
                                )
                            }
                            .setNegativeButton("Để sau", null)
                            .show()
                    }
                } else if (!silent) {
                    runOnUiThread {
                        AlertDialog.Builder(this)
                            .setTitle("EnVi đang ở bản mới nhất")
                            .setMessage("Phiên bản hiện tại: $current")
                            .setPositiveButton("OK", null)
                            .show()
                    }
                }
            } catch (_: Exception) {
            }
        }
    }
}
