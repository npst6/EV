# SPDX-License-Identifier: MIT OR Apache-2.0
# Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
# VnKey Settings UI for Windows — Native WPF (DirectX hardware-accelerated, Per-Monitor DPI,
# unified design language matching macOS VnKey: floating pill tab bar, rounded grouped cards,
# modern pill toggle switches, segmented Telex/VNI/VIQR control, adaptive Light/Dark mode).

$ErrorActionPreference = "Stop"
Add-Type -AssemblyName PresentationFramework
Add-Type -AssemblyName PresentationCore
Add-Type -AssemblyName WindowsBase
Add-Type -AssemblyName System.Windows.Forms
try {
    Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class VnKeyDpi {
    [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr dpiContext);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string lpClassName, string lpWindowName);
    [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr hWnd, uint msg, IntPtr wParam, IntPtr lParam);
}
"@ -ErrorAction SilentlyContinue
    [void][VnKeyDpi]::SetProcessDpiAwarenessContext([IntPtr](-4))
} catch {}

$cfgDir  = Join-Path $env:APPDATA "EV"
$cfgPath = Join-Path $cfgDir "config.json"
$bakPath = Join-Path $cfgDir "config.json.bak"
if (-not (Test-Path $cfgDir)) { New-Item -ItemType Directory -Force -Path $cfgDir | Out-Null }

# Default config (synced with ev-runtime & macOS VnKey)
$cfg = [ordered]@{
    vietnameseEnabled = $true
    method            = 0
    modernTone        = 1
    smartRestore      = $true
    autoCorrect       = $true
    macroEnabled      = $true
    autoUpdate        = $true
    remoteMode        = 0
    toggleHotkey      = "alt+z"
    appearanceMode    = 0
    uiLanguage        = "auto"
    macros            = [ordered]@{}
    bypassApps        = @()
}

$loadedRaw = $null
foreach ($candidate in @($cfgPath, $bakPath)) {
    if (Test-Path $candidate) {
        try {
            $txt = [System.IO.File]::ReadAllText($candidate, [System.Text.Encoding]::UTF8).TrimStart([char]0xFEFF).Trim()
            if ($txt.StartsWith("{") -and $txt.EndsWith("}")) {
                $loadedRaw = $txt
                break
            }
        } catch {}
    }
}
if ($loadedRaw) {
    try {
        $j = $loadedRaw | ConvertFrom-Json
        foreach ($k in @("method","modernTone","remoteMode","appearanceMode")) {
            if ($null -ne $j.$k) { $cfg[$k] = [int]$j.$k }
        }
        foreach ($k in @("vietnameseEnabled","smartRestore","autoCorrect","macroEnabled","autoUpdate")) {
            if ($null -ne $j.$k) { $cfg[$k] = [bool]$j.$k }
        }
        foreach ($k in @("toggleHotkey","uiLanguage")) {
            if ($null -ne $j.$k) { $cfg[$k] = [string]$j.$k }
        }
        if ($null -ne $j.macros) {
            $m = [ordered]@{}
            foreach ($p in $j.macros.PSObject.Properties) { $m[$p.Name] = [string]$p.Value }
            $cfg["macros"] = $m
        }
        if ($null -ne $j.bypassApps) {
            $cfg["bypassApps"] = @($j.bypassApps | ForEach-Object { [string]$_ })
        }
    } catch {}
}

# Language resolution (Follow System / VI / EN)
$sysLang = [System.Globalization.CultureInfo]::CurrentUICulture.TwoLetterISOLanguageName.ToLowerInvariant()
$useVi = if ($cfg.uiLanguage -eq "vi") { $true } elseif ($cfg.uiLanguage -eq "en") { $false } else { $sysLang -eq "vi" }
function T($vi, $en) { if ($useVi) { $vi } else { $en } }

# Theme resolution (Follow Windows System Dark/Light or manual override)
$sysLight = 1
try {
    $regVal = Get-ItemProperty -Path "HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize" -Name AppsUseLightTheme -ErrorAction Stop
    $sysLight = [int]$regVal.AppsUseLightTheme
} catch {}
$isDark = if ($cfg.appearanceMode -eq 2) { $true } elseif ($cfg.appearanceMode -eq 1) { $false } else { $sysLight -eq 0 }

# Palette synced 1:1 with macOS VnKey PreferencesWindow.swift
if ($isDark) {
    $cBg        = "#141417"
    $cCard      = "#1E1E22"
    $cCardHover = "#27272C"
    $cPillBg    = "#222227"
    $cPillSel   = "#34343C"
    $cBorder    = "#2E2E35"
    $cDivider   = "#2B2B32"
    $cText      = "#F5F5F7"
    $cSub       = "#98989F"
    $cAccent    = "#0A84FF"
    $cAccentHov = "#2E96FF"
    $cInputBg   = "#16161A"
    $cSwitchOff = "#3A3A42"
} else {
    $cBg        = "#F5F5F7"
    $cCard      = "#FFFFFF"
    $cCardHover = "#F8F8FA"
    $cPillBg    = "#E9E9EE"
    $cPillSel   = "#FFFFFF"
    $cBorder    = "#E2E2E8"
    $cDivider   = "#ECECF0"
    $cText      = "#1D1D1F"
    $cSub       = "#6E6E73"
    $cAccent    = "#0071E3"
    $cAccentHov = "#0077ED"
    $cInputBg   = "#F7F7FA"
    $cSwitchOff = "#D1D1D6"
}

$isAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
$statusText  = if ($isAdmin) { T "Đang hoạt động · Admin" "Active · Admin" } else { T "Đang hoạt động" "Active" }
$statusColor = "#30D158"

$tTitle      = T "Cài đặt VnKey" "VnKey Settings"
$tTabGen     = T "Cơ bản" "General"
$tTabMac     = T "Gõ tắt" "Macros"
$tTabApp     = T "Ứng dụng" "Apps"
$tTabSys     = T "Hệ thống" "System"

$tEnTitle    = T "Bật gõ tiếng Việt" "Enable Vietnamese Input"
$tEnSub      = T "Tự động ghi nhớ trạng thái V/E theo từng ứng dụng" "Automatically remembers V/E state per application"
$tMethod     = T "Kiểu gõ" "Input Method"
$tMethodSub  = T "Telex mở rộng hỗ trợ w/]/[ → ư/ơ và hoàn tác đúp phím" "Extended Telex supports w/]/[ → ư/ơ and double-key undo"
$tHotkey     = T "Phím tắt chuyển V ↔ E" "Toggle Shortcut (V ↔ E)"
$tModern     = T "Đặt dấu kiểu mới" "Modern Tone Placement"
$tModernSub  = T "Bật: hoà, khoẻ, thuý · Tắt: hòa, khỏe, thúy" "On: hoà, khoẻ, thuý · Off: hòa, khỏe, thúy"
$tSmart      = T "Smart Restore thông minh" "Smart English Restore"
$tSmartSub   = T "Tự giữ nguyên 176.634 từ tiếng Anh, mã nguồn &amp; URL" "Preserves 176,634 English words, code &amp; URLs"
$tAutoCorr   = T "Tự động sửa lỗi chính tả" "Vietnamese Auto-Correct"
$tAutoCorrS  = T "Bảo vệ 21.627 âm tiết Việt · Sửa đảo phím &amp; g/gh" "Protects 21,627 VN syllables · Fixes transpositions &amp; g/gh"
$tRemote     = T "Điều khiển từ xa" "Remote Desktop"
$tRemoteSub  = T "Chọn gõ trực tiếp nếu máy từ xa chưa cài bộ gõ Việt" "Choose direct typing if the remote PC has no VN IME"

$tMacEn      = T "Bật tính năng Gõ tắt (Macro)" "Enable Text Expansion (Macros)"
$tMacSub     = T "Tự động mở rộng từ tắt khi bấm phím cách (vd: vn → Việt Nam)" "Expands shortcut on space (e.g. vn → Việt Nam)"
$tAdd        = T "Thêm" "Add"
$tDel        = T "Xóa" "Remove"

$tAppDesc    = T "Danh sách ứng dụng luôn gõ Tiếng Anh (vd: code.exe, wt.exe)" "Processes that always pass through English (e.g. code.exe, wt.exe)"
$tTheme      = T "Giao diện" "Appearance"
$tThemeSub   = T "Đồng bộ giao diện Sáng / Tối theo Windows" "Sync Light / Dark appearance with Windows"
$tLang       = T "Ngôn ngữ ứng dụng" "App Language"
$tAutoUpd    = T "Tự động cập nhật im lặng" "Silent Auto-Update"
$tAutoUpdS   = T "Tự kiểm tra và cập nhật phiên bản mới không làm phiền" "Automatically checks and installs updates silently"
$tBtnAdmin   = T "Bật tự khởi động (Admin)" "Enable Admin Auto-Start"
$tBtnUpdate  = T "Kiểm tra cập nhật ngay" "Check for Updates"
$tBtnExport  = T "Xuất cấu hình (.json)" "Export Config (.json)"
$tBtnImport  = T "Nhập cấu hình (.json)" "Import Config (.json)"
$tSave       = T "Lưu &amp; Áp dụng" "Save &amp; Apply"

[xml]$xaml = @"
<Window xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
        xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
        Title="$tTitle"
        Width="660" Height="592"
        WindowStyle="None"
        AllowsTransparency="True"
        ResizeMode="NoResize"
        WindowStartupLocation="CenterScreen"
        Background="Transparent"
        Foreground="$cText"
        FontFamily="Segoe UI Variable, Segoe UI, Arial"
        UseLayoutRounding="True"
        SnapsToDevicePixels="True">
    <Window.Resources>
        <!-- Modern iOS/macOS Pill Toggle Switch -->
        <Style x:Key="PillSwitch" TargetType="CheckBox">
            <Setter Property="Cursor" Value="Hand"/>
            <Setter Property="VerticalAlignment" Value="Center"/>
            <Setter Property="Template">
                <Setter.Value>
                    <ControlTemplate TargetType="CheckBox">
                        <Border x:Name="Track" Width="42" Height="24" CornerRadius="12" Background="$cSwitchOff" Padding="2">
                            <Ellipse x:Name="Thumb" Width="20" Height="20" Fill="#FFFFFF" HorizontalAlignment="Left">
                                <Ellipse.Effect>
                                    <DropShadowEffect BlurRadius="4" ShadowDepth="1" Opacity="0.25" Color="#000000"/>
                                </Ellipse.Effect>
                            </Ellipse>
                        </Border>
                        <ControlTemplate.Triggers>
                            <Trigger Property="IsChecked" Value="True">
                                <Setter TargetName="Track" Property="Background" Value="#34C759"/>
                                <Setter TargetName="Thumb" Property="HorizontalAlignment" Value="Right"/>
                            </Trigger>
                        </ControlTemplate.Triggers>
                    </ControlTemplate>
                </Setter.Value>
            </Setter>
        </Style>

        <!-- Capsule Navigation Tab Button -->
        <Style x:Key="NavPill" TargetType="RadioButton">
            <Setter Property="Foreground" Value="$cSub"/>
            <Setter Property="Background" Value="Transparent"/>
            <Setter Property="FontSize" Value="12.5"/>
            <Setter Property="FontWeight" Value="SemiBold"/>
            <Setter Property="Padding" Value="13,6"/>
            <Setter Property="Cursor" Value="Hand"/>
            <Setter Property="Template">
                <Setter.Value>
                    <ControlTemplate TargetType="RadioButton">
                        <Border x:Name="Bd" Background="{TemplateBinding Background}" CornerRadius="12" Padding="{TemplateBinding Padding}">
                            <ContentPresenter HorizontalAlignment="Center" VerticalAlignment="Center"/>
                        </Border>
                        <ControlTemplate.Triggers>
                            <Trigger Property="IsChecked" Value="True">
                                <Setter TargetName="Bd" Property="Background" Value="$cPillSel"/>
                                <Setter Property="Foreground" Value="$cText"/>
                            </Trigger>
                            <Trigger Property="IsMouseOver" Value="True">
                                <Setter Property="Foreground" Value="$cText"/>
                            </Trigger>
                        </ControlTemplate.Triggers>
                    </ControlTemplate>
                </Setter.Value>
            </Setter>
        </Style>

        <!-- Segmented Control Option (Telex / VNI / VIQR) -->
        <Style x:Key="SegBtn" TargetType="RadioButton">
            <Setter Property="Foreground" Value="$cSub"/>
            <Setter Property="Background" Value="Transparent"/>
            <Setter Property="FontSize" Value="12"/>
            <Setter Property="FontWeight" Value="SemiBold"/>
            <Setter Property="Padding" Value="14,5"/>
            <Setter Property="Cursor" Value="Hand"/>
            <Setter Property="Template">
                <Setter.Value>
                    <ControlTemplate TargetType="RadioButton">
                        <Border x:Name="Bd" Background="{TemplateBinding Background}" CornerRadius="7" Padding="{TemplateBinding Padding}">
                            <ContentPresenter HorizontalAlignment="Center" VerticalAlignment="Center"/>
                        </Border>
                        <ControlTemplate.Triggers>
                            <Trigger Property="IsChecked" Value="True">
                                <Setter TargetName="Bd" Property="Background" Value="$cAccent"/>
                                <Setter Property="Foreground" Value="#FFFFFF"/>
                            </Trigger>
                        </ControlTemplate.Triggers>
                    </ControlTemplate>
                </Setter.Value>
            </Setter>
        </Style>

        <!-- Modern Grouped Card -->
        <Style x:Key="Card" TargetType="Border">
            <Setter Property="Background" Value="$cCard"/>
            <Setter Property="BorderBrush" Value="$cBorder"/>
            <Setter Property="BorderThickness" Value="1"/>
            <Setter Property="CornerRadius" Value="14"/>
            <Setter Property="Padding" Value="16,4"/>
            <Setter Property="Margin" Value="0,0,0,12"/>
        </Style>

        <!-- Primary & Secondary Rounded Buttons -->
        <Style x:Key="PrimaryBtn" TargetType="Button">
            <Setter Property="Background" Value="$cAccent"/>
            <Setter Property="Foreground" Value="#FFFFFF"/>
            <Setter Property="FontSize" Value="13"/>
            <Setter Property="FontWeight" Value="SemiBold"/>
            <Setter Property="Padding" Value="18,8"/>
            <Setter Property="Cursor" Value="Hand"/>
            <Setter Property="Template">
                <Setter.Value>
                    <ControlTemplate TargetType="Button">
                        <Border x:Name="Bd" Background="{TemplateBinding Background}" CornerRadius="9" Padding="{TemplateBinding Padding}">
                            <ContentPresenter HorizontalAlignment="Center" VerticalAlignment="Center"/>
                        </Border>
                        <ControlTemplate.Triggers>
                            <Trigger Property="IsMouseOver" Value="True">
                                <Setter TargetName="Bd" Property="Background" Value="$cAccentHov"/>
                            </Trigger>
                        </ControlTemplate.Triggers>
                    </ControlTemplate>
                </Setter.Value>
            </Setter>
        </Style>

        <Style x:Key="SecondaryBtn" TargetType="Button">
            <Setter Property="Background" Value="$cPillBg"/>
            <Setter Property="Foreground" Value="$cText"/>
            <Setter Property="BorderBrush" Value="$cBorder"/>
            <Setter Property="BorderThickness" Value="1"/>
            <Setter Property="FontSize" Value="12.5"/>
            <Setter Property="FontWeight" Value="Medium"/>
            <Setter Property="Padding" Value="14,7"/>
            <Setter Property="Cursor" Value="Hand"/>
            <Setter Property="Template">
                <Setter.Value>
                    <ControlTemplate TargetType="Button">
                        <Border x:Name="Bd" Background="{TemplateBinding Background}" BorderBrush="{TemplateBinding BorderBrush}" BorderThickness="{TemplateBinding BorderThickness}" CornerRadius="9" Padding="{TemplateBinding Padding}">
                            <ContentPresenter HorizontalAlignment="Center" VerticalAlignment="Center"/>
                        </Border>
                        <ControlTemplate.Triggers>
                            <Trigger Property="IsMouseOver" Value="True">
                                <Setter TargetName="Bd" Property="Background" Value="$cCardHover"/>
                            </Trigger>
                        </ControlTemplate.Triggers>
                    </ControlTemplate>
                </Setter.Value>
            </Setter>
        </Style>

        <Style x:Key="WinCtrlBtn" TargetType="Button">
            <Setter Property="Width" Value="28"/>
            <Setter Property="Height" Value="28"/>
            <Setter Property="Background" Value="Transparent"/>
            <Setter Property="Foreground" Value="$cSub"/>
            <Setter Property="FontSize" Value="12"/>
            <Setter Property="Cursor" Value="Hand"/>
            <Setter Property="Template">
                <Setter.Value>
                    <ControlTemplate TargetType="Button">
                        <Border x:Name="Bd" Background="{TemplateBinding Background}" CornerRadius="8">
                            <ContentPresenter HorizontalAlignment="Center" VerticalAlignment="Center"/>
                        </Border>
                        <ControlTemplate.Triggers>
                            <Trigger Property="IsMouseOver" Value="True">
                                <Setter TargetName="Bd" Property="Background" Value="$cPillBg"/>
                                <Setter Property="Foreground" Value="$cText"/>
                            </Trigger>
                        </ControlTemplate.Triggers>
                    </ControlTemplate>
                </Setter.Value>
            </Setter>
        </Style>

        <!-- Modern Dark/Light ComboBox matching macOS NSPopUpButton -->
        <Style TargetType="ComboBoxItem">
            <Setter Property="Foreground" Value="$cText"/>
            <Setter Property="Background" Value="$cCard"/>
            <Setter Property="Padding" Value="10,6"/>
            <Setter Property="FontSize" Value="12.5"/>
            <Setter Property="Cursor" Value="Hand"/>
            <Setter Property="Template">
                <Setter.Value>
                    <ControlTemplate TargetType="ComboBoxItem">
                        <Border x:Name="Bd" Background="{TemplateBinding Background}" Padding="{TemplateBinding Padding}" CornerRadius="6" Margin="2,1">
                            <ContentPresenter/>
                        </Border>
                        <ControlTemplate.Triggers>
                            <Trigger Property="IsHighlighted" Value="True">
                                <Setter TargetName="Bd" Property="Background" Value="$cAccent"/>
                                <Setter Property="Foreground" Value="#FFFFFF"/>
                            </Trigger>
                        </ControlTemplate.Triggers>
                    </ControlTemplate>
                </Setter.Value>
            </Setter>
        </Style>

        <Style TargetType="ComboBox">
            <Setter Property="Foreground" Value="$cText"/>
            <Setter Property="Background" Value="$cPillBg"/>
            <Setter Property="BorderBrush" Value="$cBorder"/>
            <Setter Property="BorderThickness" Value="1"/>
            <Setter Property="FontSize" Value="12.5"/>
            <Setter Property="Cursor" Value="Hand"/>
            <Setter Property="Template">
                <Setter.Value>
                    <ControlTemplate TargetType="ComboBox">
                        <Grid>
                            <ToggleButton x:Name="ToggleButton"
                                          Focusable="False"
                                          IsChecked="{Binding IsDropDownOpen, Mode=TwoWay, RelativeSource={RelativeSource TemplatedParent}}"
                                          ClickMode="Press">
                                <ToggleButton.Template>
                                    <ControlTemplate TargetType="ToggleButton">
                                        <Border x:Name="Bd" Background="$cPillBg" BorderBrush="$cBorder" BorderThickness="1" CornerRadius="8" Padding="10,0,8,0">
                                            <Grid>
                                                <Grid.ColumnDefinitions>
                                                    <ColumnDefinition Width="*"/>
                                                    <ColumnDefinition Width="Auto"/>
                                                </Grid.ColumnDefinitions>
                                                <TextBlock Grid.Column="1" Text="▾" Foreground="$cSub" FontSize="11" VerticalAlignment="Center" Margin="6,0,0,0"/>
                                            </Grid>
                                        </Border>
                                        <ControlTemplate.Triggers>
                                            <Trigger Property="IsMouseOver" Value="True">
                                                <Setter TargetName="Bd" Property="Background" Value="$cCardHover"/>
                                            </Trigger>
                                        </ControlTemplate.Triggers>
                                    </ControlTemplate>
                                </ToggleButton.Template>
                            </ToggleButton>
                            <ContentPresenter x:Name="ContentSite"
                                              IsHitTestVisible="False"
                                              Content="{TemplateBinding SelectionBoxItem}"
                                              ContentTemplate="{TemplateBinding SelectionBoxItemTemplate}"
                                              Margin="10,0,26,0"
                                              VerticalAlignment="Center"
                                              HorizontalAlignment="Left"/>
                            <Popup x:Name="Popup"
                                   Placement="Bottom"
                                   IsOpen="{TemplateBinding IsDropDownOpen}"
                                   AllowsTransparency="True"
                                   Focusable="False"
                                   PopupAnimation="Slide">
                                <Border Background="$cCard" BorderBrush="$cBorder" BorderThickness="1" CornerRadius="10" Margin="0,4,0,0" Padding="2" MinWidth="{TemplateBinding ActualWidth}">
                                    <ScrollViewer MaxHeight="200" VerticalScrollBarVisibility="Auto">
                                        <StackPanel IsItemsHost="True"/>
                                    </ScrollViewer>
                                </Border>
                            </Popup>
                        </Grid>
                    </ControlTemplate>
                </Setter.Value>
            </Setter>
        </Style>

        <Style x:Key="InputBox" TargetType="TextBox">
            <Setter Property="Background" Value="$cInputBg"/>
            <Setter Property="Foreground" Value="$cText"/>
            <Setter Property="BorderBrush" Value="$cBorder"/>
            <Setter Property="BorderThickness" Value="1"/>
            <Setter Property="Padding" Value="10,6"/>
            <Setter Property="FontSize" Value="12.5"/>
            <Setter Property="CaretBrush" Value="$cText"/>
        </Style>
    </Window.Resources>

    <Border Background="$cBg" BorderBrush="$cBorder" BorderThickness="1" CornerRadius="16" Margin="14">
        <Border.Effect>
            <DropShadowEffect BlurRadius="22" ShadowDepth="4" Opacity="0.28" Color="#000000"/>
        </Border.Effect>
        <Grid Margin="20,14,20,14">
        <Grid.RowDefinitions>
            <RowDefinition Height="Auto"/>
            <RowDefinition Height="*"/>
            <RowDefinition Height="Auto"/>
        </Grid.RowDefinitions>

        <!-- Unified Draggable Top Header (Brand + Live Status + Floating Capsule Tab Bar + Window Controls) -->
        <Grid x:Name="HeaderDrag" Grid.Row="0" Background="Transparent" Margin="0,0,0,14">
            <StackPanel Orientation="Horizontal" VerticalAlignment="Center" HorizontalAlignment="Left">
                <Border Width="36" Height="36" CornerRadius="10" Background="#EB3833" Margin="0,0,10,0">
                    <TextBlock Text="V" Foreground="#FFFFFF" FontSize="20" FontWeight="Bold" HorizontalAlignment="Center" VerticalAlignment="Center"/>
                </Border>
                <StackPanel VerticalAlignment="Center">
                    <TextBlock Text="VnKey" FontSize="17" FontWeight="Bold" Foreground="$cText"/>
                    <StackPanel Orientation="Horizontal" Margin="0,1,0,0">
                        <Ellipse Width="7" Height="7" Fill="$statusColor" VerticalAlignment="Center" Margin="0,0,5,0"/>
                        <TextBlock Text="$statusText" FontSize="11" Foreground="$statusColor" FontWeight="SemiBold"/>
                    </StackPanel>
                </StackPanel>
            </StackPanel>

            <StackPanel Orientation="Horizontal" HorizontalAlignment="Right" VerticalAlignment="Center">
                <Border Background="$cPillBg" BorderBrush="$cBorder" BorderThickness="1" CornerRadius="15" Padding="3" Margin="0,0,10,0">
                    <StackPanel Orientation="Horizontal">
                        <RadioButton x:Name="NavGen" Style="{StaticResource NavPill}" GroupName="Nav" Content="$tTabGen" IsChecked="True"/>
                        <RadioButton x:Name="NavMac" Style="{StaticResource NavPill}" GroupName="Nav" Content="$tTabMac"/>
                        <RadioButton x:Name="NavApp" Style="{StaticResource NavPill}" GroupName="Nav" Content="$tTabApp"/>
                        <RadioButton x:Name="NavSys" Style="{StaticResource NavPill}" GroupName="Nav" Content="$tTabSys"/>
                    </StackPanel>
                </Border>
                <Button x:Name="BtnMin"   Style="{StaticResource WinCtrlBtn}" Content="—" Margin="0,0,2,0"/>
                <Button x:Name="BtnClose" Style="{StaticResource WinCtrlBtn}" Content="✕"/>
            </StackPanel>
        </Grid>

        <!-- Page Container -->
        <Grid Grid.Row="1">
            <!-- PAGE 1: GENERAL -->
            <ScrollViewer x:Name="PageGen" VerticalScrollBarVisibility="Auto">
                <StackPanel>
                    <Border Style="{StaticResource Card}">
                        <StackPanel>
                            <Grid Margin="0,10">
                                <StackPanel HorizontalAlignment="Left" VerticalAlignment="Center">
                                    <TextBlock Text="$tEnTitle" FontSize="13.5" FontWeight="SemiBold"/>
                                    <TextBlock Text="$tEnSub" FontSize="11.5" Foreground="$cSub" Margin="0,2,0,0"/>
                                </StackPanel>
                                <CheckBox x:Name="SwEnabled" Style="{StaticResource PillSwitch}" HorizontalAlignment="Right"/>
                            </Grid>
                            <Rectangle Height="1" Fill="$cDivider"/>
                            <Grid Margin="0,10">
                                <StackPanel HorizontalAlignment="Left" VerticalAlignment="Center">
                                    <TextBlock Text="$tMethod" FontSize="13.5" FontWeight="SemiBold"/>
                                    <TextBlock Text="$tMethodSub" FontSize="11.5" Foreground="$cSub" Margin="0,2,0,0"/>
                                </StackPanel>
                                <Border Background="$cPillBg" CornerRadius="9" Padding="2" HorizontalAlignment="Right" VerticalAlignment="Center">
                                    <StackPanel Orientation="Horizontal">
                                        <RadioButton x:Name="SegTelex" Style="{StaticResource SegBtn}" GroupName="Method" Content="Telex"/>
                                        <RadioButton x:Name="SegVni"   Style="{StaticResource SegBtn}" GroupName="Method" Content="VNI"/>
                                        <RadioButton x:Name="SegViqr"  Style="{StaticResource SegBtn}" GroupName="Method" Content="VIQR"/>
                                    </StackPanel>
                                </Border>
                            </Grid>
                            <Rectangle Height="1" Fill="$cDivider"/>
                            <Grid Margin="0,10">
                                <TextBlock Text="$tHotkey" FontSize="13.5" FontWeight="SemiBold" VerticalAlignment="Center"/>
                                <ComboBox x:Name="CbHotkey" Width="178" Height="28" HorizontalAlignment="Right" VerticalContentAlignment="Center"/>
                            </Grid>
                        </StackPanel>
                    </Border>

                    <Border Style="{StaticResource Card}">
                        <StackPanel>
                            <Grid Margin="0,10">
                                <StackPanel HorizontalAlignment="Left" VerticalAlignment="Center">
                                    <TextBlock Text="$tModern" FontSize="13.5" FontWeight="SemiBold"/>
                                    <TextBlock Text="$tModernSub" FontSize="11.5" Foreground="$cSub" Margin="0,2,0,0"/>
                                </StackPanel>
                                <CheckBox x:Name="SwModern" Style="{StaticResource PillSwitch}" HorizontalAlignment="Right"/>
                            </Grid>
                            <Rectangle Height="1" Fill="$cDivider"/>
                            <Grid Margin="0,10">
                                <StackPanel HorizontalAlignment="Left" VerticalAlignment="Center">
                                    <TextBlock Text="$tSmart" FontSize="13.5" FontWeight="SemiBold"/>
                                    <TextBlock Text="$tSmartSub" FontSize="11.5" Foreground="$cSub" Margin="0,2,0,0"/>
                                </StackPanel>
                                <CheckBox x:Name="SwSmart" Style="{StaticResource PillSwitch}" HorizontalAlignment="Right"/>
                            </Grid>
                            <Rectangle Height="1" Fill="$cDivider"/>
                            <Grid Margin="0,10">
                                <StackPanel HorizontalAlignment="Left" VerticalAlignment="Center">
                                    <TextBlock Text="$tAutoCorr" FontSize="13.5" FontWeight="SemiBold"/>
                                    <TextBlock Text="$tAutoCorrS" FontSize="11.5" Foreground="$cSub" Margin="0,2,0,0"/>
                                </StackPanel>
                                <CheckBox x:Name="SwAutoCorrect" Style="{StaticResource PillSwitch}" HorizontalAlignment="Right"/>
                            </Grid>
                            <Rectangle Height="1" Fill="$cDivider"/>
                            <Grid Margin="0,10">
                                <StackPanel HorizontalAlignment="Left" VerticalAlignment="Center">
                                    <TextBlock Text="$tRemote" FontSize="13.5" FontWeight="SemiBold"/>
                                    <TextBlock Text="$tRemoteSub" FontSize="11.5" Foreground="$cSub" Margin="0,2,0,0"/>
                                </StackPanel>
                                <ComboBox x:Name="CbRemote" Width="210" Height="28" HorizontalAlignment="Right" VerticalContentAlignment="Center"/>
                            </Grid>
                        </StackPanel>
                    </Border>
                </StackPanel>
            </ScrollViewer>

            <!-- PAGE 2: MACROS -->
            <Grid x:Name="PageMac" Visibility="Collapsed">
                <Grid.RowDefinitions>
                    <RowDefinition Height="Auto"/>
                    <RowDefinition Height="*"/>
                    <RowDefinition Height="Auto"/>
                </Grid.RowDefinitions>
                <Border Grid.Row="0" Style="{StaticResource Card}">
                    <Grid Margin="0,10">
                        <StackPanel HorizontalAlignment="Left" VerticalAlignment="Center">
                            <TextBlock Text="$tMacEn" FontSize="13.5" FontWeight="SemiBold"/>
                            <TextBlock Text="$tMacSub" FontSize="11.5" Foreground="$cSub" Margin="0,2,0,0"/>
                        </StackPanel>
                        <CheckBox x:Name="SwMacro" Style="{StaticResource PillSwitch}" HorizontalAlignment="Right"/>
                    </Grid>
                </Border>
                <Border Grid.Row="1" Style="{StaticResource Card}" Padding="8">
                    <ListBox x:Name="LbMacros" Background="Transparent" Foreground="$cText" BorderThickness="0" FontSize="13"/>
                </Border>
                <Grid Grid.Row="2" Margin="0,0,0,8">
                    <Grid.ColumnDefinitions>
                        <ColumnDefinition Width="120"/>
                        <ColumnDefinition Width="*"/>
                        <ColumnDefinition Width="Auto"/>
                        <ColumnDefinition Width="Auto"/>
                    </Grid.ColumnDefinitions>
                    <TextBox x:Name="TxtTrig" Style="{StaticResource InputBox}" Grid.Column="0" Margin="0,0,8,0"/>
                    <TextBox x:Name="TxtRepl" Style="{StaticResource InputBox}" Grid.Column="1" Margin="0,0,8,0"/>
                    <Button x:Name="BtnAddMac" Style="{StaticResource PrimaryBtn}" Content="$tAdd" Grid.Column="2" Margin="0,0,6,0" Padding="14,6"/>
                    <Button x:Name="BtnDelMac" Style="{StaticResource SecondaryBtn}" Content="$tDel" Grid.Column="3" Padding="12,6"/>
                </Grid>
            </Grid>

            <!-- PAGE 3: APPS -->
            <Grid x:Name="PageApp" Visibility="Collapsed">
                <Grid.RowDefinitions>
                    <RowDefinition Height="Auto"/>
                    <RowDefinition Height="*"/>
                    <RowDefinition Height="Auto"/>
                </Grid.RowDefinitions>
                <TextBlock Grid.Row="0" Text="$tAppDesc" FontSize="12.5" Foreground="$cSub" Margin="4,0,0,10"/>
                <Border Grid.Row="1" Style="{StaticResource Card}" Padding="8">
                    <ListBox x:Name="LbApps" Background="Transparent" Foreground="$cText" BorderThickness="0" FontSize="13"/>
                </Border>
                <Grid Grid.Row="2" Margin="0,0,0,8">
                    <Grid.ColumnDefinitions>
                        <ColumnDefinition Width="*"/>
                        <ColumnDefinition Width="Auto"/>
                        <ColumnDefinition Width="Auto"/>
                    </Grid.ColumnDefinitions>
                    <TextBox x:Name="TxtApp" Style="{StaticResource InputBox}" Grid.Column="0" Margin="0,0,8,0"/>
                    <Button x:Name="BtnAddApp" Style="{StaticResource PrimaryBtn}" Content="$tAdd" Grid.Column="1" Margin="0,0,6,0" Padding="14,6"/>
                    <Button x:Name="BtnDelApp" Style="{StaticResource SecondaryBtn}" Content="$tDel" Grid.Column="2" Padding="12,6"/>
                </Grid>
            </Grid>

            <!-- PAGE 4: SYSTEM -->
            <StackPanel x:Name="PageSys" Visibility="Collapsed">
                <Border Style="{StaticResource Card}">
                    <StackPanel>
                        <Grid Margin="0,10">
                            <StackPanel HorizontalAlignment="Left" VerticalAlignment="Center">
                                <TextBlock Text="$tTheme" FontSize="13.5" FontWeight="SemiBold"/>
                                <TextBlock Text="$tThemeSub" FontSize="11.5" Foreground="$cSub" Margin="0,2,0,0"/>
                            </StackPanel>
                            <ComboBox x:Name="CbTheme" Width="178" Height="28" HorizontalAlignment="Right" VerticalContentAlignment="Center"/>
                        </Grid>
                        <Rectangle Height="1" Fill="$cDivider"/>
                        <Grid Margin="0,10">
                            <TextBlock Text="$tLang" FontSize="13.5" FontWeight="SemiBold" VerticalAlignment="Center"/>
                            <ComboBox x:Name="CbLang" Width="178" Height="28" HorizontalAlignment="Right" VerticalContentAlignment="Center"/>
                        </Grid>
                        <Rectangle Height="1" Fill="$cDivider"/>
                        <Grid Margin="0,10">
                            <StackPanel HorizontalAlignment="Left" VerticalAlignment="Center">
                                <TextBlock Text="$tAutoUpd" FontSize="13.5" FontWeight="SemiBold"/>
                                <TextBlock Text="$tAutoUpdS" FontSize="11.5" Foreground="$cSub" Margin="0,2,0,0"/>
                            </StackPanel>
                            <CheckBox x:Name="SwAutoUpdate" Style="{StaticResource PillSwitch}" HorizontalAlignment="Right"/>
                        </Grid>
                    </StackPanel>
                </Border>

                <Border Style="{StaticResource Card}" Padding="14">
                    <UniformGrid Columns="2" Rows="2">
                        <Button x:Name="BtnAdmin"  Style="{StaticResource SecondaryBtn}" Content="$tBtnAdmin"  Margin="0,0,6,6"/>
                        <Button x:Name="BtnUpdate" Style="{StaticResource SecondaryBtn}" Content="$tBtnUpdate" Margin="6,0,0,6"/>
                        <Button x:Name="BtnExport" Style="{StaticResource SecondaryBtn}" Content="$tBtnExport" Margin="0,6,6,0"/>
                        <Button x:Name="BtnImport" Style="{StaticResource SecondaryBtn}" Content="$tBtnImport" Margin="6,6,0,0"/>
                    </UniformGrid>
                </Border>
            </StackPanel>
        </Grid>

        <!-- Unified Footer + Save Button -->
        <Grid Grid.Row="2" Margin="0,8,0,0">
            <StackPanel VerticalAlignment="Center" HorizontalAlignment="Left">
                <TextBlock x:Name="LblStatus" FontSize="12" Foreground="#30D158" FontWeight="SemiBold"/>
                <TextBlock Text="VnKey v1.0.6 · 100% Offline · 198.261 từ · Copyright © 2026 Nguyen Phuc Son Tung" FontSize="10.5" Foreground="$cSub" Margin="0,2,0,0"/>
            </StackPanel>
            <Button x:Name="BtnSave" Style="{StaticResource PrimaryBtn}" Content="$tSave" HorizontalAlignment="Right" VerticalAlignment="Center"/>
        </Grid>
    </Grid>
    </Border>
</Window>
"@

$reader = New-Object System.Xml.XmlNodeReader $xaml
$win = [Windows.Markup.XamlReader]::Load($reader)

# Set window icon if bundled EV.ico exists
$icoPath = Join-Path $PSScriptRoot "EV.ico"
if (Test-Path $icoPath) {
    try { $win.Icon = [System.Windows.Media.Imaging.BitmapFrame]::Create([Uri]::new($icoPath)) } catch {}
}

# Bind controls
$navGen        = $win.FindName("NavGen")
$headerDrag    = $win.FindName("HeaderDrag")
$btnMin        = $win.FindName("BtnMin")
$btnClose      = $win.FindName("BtnClose")
$headerDrag.Add_MouseLeftButtonDown({ try { $win.DragMove() } catch {} })
$btnMin.Add_Click({ $win.WindowState = "Minimized" })
$btnClose.Add_Click({ $win.Close() })
$navMac        = $win.FindName("NavMac")
$navApp        = $win.FindName("NavApp")
$navSys        = $win.FindName("NavSys")
$pageGen       = $win.FindName("PageGen")
$pageMac       = $win.FindName("PageMac")
$pageApp       = $win.FindName("PageApp")
$pageSys       = $win.FindName("PageSys")

$swEnabled     = $win.FindName("SwEnabled")
$segTelex      = $win.FindName("SegTelex")
$segVni        = $win.FindName("SegVni")
$segViqr       = $win.FindName("SegViqr")
$cbHotkey      = $win.FindName("CbHotkey")
$swModern      = $win.FindName("SwModern")
$swSmart       = $win.FindName("SwSmart")
$swAutoCorrect = $win.FindName("SwAutoCorrect")
$cbRemote      = $win.FindName("CbRemote")

$swMacro       = $win.FindName("SwMacro")
$lbMacros      = $win.FindName("LbMacros")
$txtTrig       = $win.FindName("TxtTrig")
$txtRepl       = $win.FindName("TxtRepl")
$btnAddMac     = $win.FindName("BtnAddMac")
$btnDelMac     = $win.FindName("BtnDelMac")

$lbApps        = $win.FindName("LbApps")
$txtApp        = $win.FindName("TxtApp")
$btnAddApp     = $win.FindName("BtnAddApp")
$btnDelApp     = $win.FindName("BtnDelApp")

$cbTheme       = $win.FindName("CbTheme")
$cbLang        = $win.FindName("CbLang")
$swAutoUpdate  = $win.FindName("SwAutoUpdate")
$btnAdmin      = $win.FindName("BtnAdmin")
$btnUpdate     = $win.FindName("BtnUpdate")
$btnExport     = $win.FindName("BtnExport")
$btnImport     = $win.FindName("BtnImport")
$lblStatus     = $win.FindName("LblStatus")
$btnSave       = $win.FindName("BtnSave")

# Tab switching
function Select-Tab($idx) {
    $pageGen.Visibility = if ($idx -eq 0) { "Visible" } else { "Collapsed" }
    $pageMac.Visibility = if ($idx -eq 1) { "Visible" } else { "Collapsed" }
    $pageApp.Visibility = if ($idx -eq 2) { "Visible" } else { "Collapsed" }
    $pageSys.Visibility = if ($idx -eq 3) { "Visible" } else { "Collapsed" }
}
$navGen.Add_Checked({ Select-Tab 0 })
$navMac.Add_Checked({ Select-Tab 1 })
$navApp.Add_Checked({ Select-Tab 2 })
$navSys.Add_Checked({ Select-Tab 3 })

# Populate initial values
$swEnabled.IsChecked     = [bool]$cfg.vietnameseEnabled
$segTelex.IsChecked      = ($cfg.method -eq 0)
$segVni.IsChecked        = ($cfg.method -eq 1)
$segViqr.IsChecked       = ($cfg.method -eq 2)
$swModern.IsChecked      = ($cfg.modernTone -ne 0)
$swSmart.IsChecked       = [bool]$cfg.smartRestore
$swAutoCorrect.IsChecked = [bool]$cfg.autoCorrect
$swMacro.IsChecked       = [bool]$cfg.macroEnabled
$swAutoUpdate.IsChecked  = $true
$swAutoUpdate.IsEnabled  = $false

$hkValues = @("alt+z", "ctrl+shift", "ctrl+shift+z", "ctrl+shift+e", "ctrl+alt+e")
@("Alt + Z", "Ctrl + Shift", "Ctrl + Shift + Z", "Ctrl + Shift + E", "Ctrl + Alt + E") | ForEach-Object { [void]$cbHotkey.Items.Add($_) }
$hkIdx = [Array]::IndexOf($hkValues, ([string]$cfg.toggleHotkey).ToLowerInvariant())
$cbHotkey.SelectedIndex = if ($hkIdx -ge 0) { $hkIdx } else { 0 }

[void]$cbRemote.Items.Add((T "Tự nhường máy từ xa" "Yield to remote IME"))
[void]$cbRemote.Items.Add((T "Gõ trực tiếp từ máy này" "Type directly from here"))
$cbRemote.SelectedIndex = [Math]::Min([Math]::Max([int]$cfg.remoteMode, 0), 1)

[void]$cbTheme.Items.Add((T "Theo hệ thống" "Follow System"))
[void]$cbTheme.Items.Add((T "Sáng" "Light"))
[void]$cbTheme.Items.Add((T "Tối" "Dark"))
$cbTheme.SelectedIndex = [Math]::Min([Math]::Max([int]$cfg.appearanceMode, 0), 2)

[void]$cbLang.Items.Add((T "Theo hệ thống" "Follow System"))
[void]$cbLang.Items.Add("Tiếng Việt")
[void]$cbLang.Items.Add("English")
$cbLang.SelectedIndex = if ($cfg.uiLanguage -eq "vi") { 1 } elseif ($cfg.uiLanguage -eq "en") { 2 } else { 0 }

function Refresh-Macros {
    $lbMacros.Items.Clear()
    foreach ($k in $cfg["macros"].Keys) { [void]$lbMacros.Items.Add("$k  →  $($cfg['macros'][$k])") }
}
function Refresh-Apps {
    $lbApps.Items.Clear()
    foreach ($a in $cfg["bypassApps"]) { [void]$lbApps.Items.Add($a) }
}
Refresh-Macros
Refresh-Apps

$btnAddMac.Add_Click({
    $k = $txtTrig.Text.Trim()
    $v = $txtRepl.Text.Trim()
    if ($k -ne "" -and $v -ne "") {
        $cfg["macros"][$k] = $v
        $txtTrig.Text = ""; $txtRepl.Text = ""
        Refresh-Macros
    }
})
$btnDelMac.Add_Click({
    if ($lbMacros.SelectedIndex -ge 0) {
        $k = ([string]$lbMacros.SelectedItem -split "  →  ", 2)[0]
        $cfg["macros"].Remove($k)
        Refresh-Macros
    }
})
$btnAddApp.Add_Click({
    $a = $txtApp.Text.Trim()
    if ($a -ne "" -and ($cfg["bypassApps"] -notcontains $a)) {
        $cfg["bypassApps"] = @($cfg["bypassApps"]) + $a
        $txtApp.Text = ""
        Refresh-Apps
    }
})
$btnDelApp.Add_Click({
    if ($lbApps.SelectedIndex -ge 0) {
        $sel = [string]$lbApps.SelectedItem
        $cfg["bypassApps"] = @($cfg["bypassApps"] | Where-Object { $_ -ne $sel })
        Refresh-Apps
    }
})

$btnAdmin.Add_Click({
    $exe = Join-Path $PSScriptRoot "VnKey.exe"
    if (Test-Path $exe) {
        try {
            Start-Process schtasks.exe -Verb RunAs -WindowStyle Hidden -ArgumentList "/create /tn `"VnKey-AutoStart`" /tr `"`"`"$exe`"`"`" /sc onlogon /rl highest /f" -Wait
            $lblStatus.Text = T "✓ Đã bật tự khởi động cùng Windows (quyền Admin)." "✓ Enabled Admin auto-start with Windows."
        } catch {}
    }
})

$btnUpdate.Add_Click({
    $lblStatus.Text = T "Đang kiểm tra & cập nhật im lặng…" "Checking & updating silently…"
    try {
        [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
        $rel = Invoke-RestMethod -Uri "https://api.github.com/repos/npst6/VnKey/releases/latest" -Headers @{ "User-Agent" = "VnKey-AutoUpdater" } -TimeoutSec 8
        $tag = [string]$rel.tag_name
        $ref = if ($tag -match '^v[0-9]+\.[0-9]+\.[0-9]+$') { $tag } else { "main" }
        Start-Process powershell.exe -WindowStyle Hidden -ArgumentList "-NoProfile -ExecutionPolicy Bypass -Command `"irm https://raw.githubusercontent.com/npst6/VnKey/$ref/scripts/install-windows.ps1 | iex`""
        $lblStatus.Text = T "✓ Đang tự cập nhật lên $tag (xác thực SHA-256)…" "✓ Updating silently to $tag (SHA-256 verified)…"
    } catch {
        $lblStatus.Text = T "Không kết nối được GitHub." "Could not reach GitHub."
    }
})

$btnExport.Add_Click({
    $dlg = New-Object Microsoft.Win32.SaveFileDialog
    $dlg.Filter = "JSON (*.json)|*.json"
    $dlg.FileName = "vnkey-config.json"
    if ($dlg.ShowDialog() -eq $true -and (Test-Path $cfgPath)) {
        Copy-Item -Path $cfgPath -Destination $dlg.FileName -Force
        $lblStatus.Text = T "✓ Đã xuất file cấu hình." "✓ Config exported."
    }
})

$btnImport.Add_Click({
    $dlg = New-Object Microsoft.Win32.OpenFileDialog
    $dlg.Filter = "JSON (*.json)|*.json"
    if ($dlg.ShowDialog() -eq $true) {
        try {
            $null = (Get-Content -Path $dlg.FileName -Raw -Encoding UTF8) | ConvertFrom-Json
            if (Test-Path $cfgPath) { Copy-Item -Path $cfgPath -Destination $bakPath -Force -ErrorAction SilentlyContinue }
            Copy-Item -Path $dlg.FileName -Destination $cfgPath -Force
            $lblStatus.Text = T "✓ Đã nhập cấu hình (mở lại để thấy thay đổi)." "✓ Config imported (reopen to refresh)."
        } catch {
            $lblStatus.Text = T "⚠ File JSON không hợp lệ." "⚠ Invalid JSON file."
        }
    }
})

$btnSave.Add_Click({
    $oldAppearance         = $cfg.appearanceMode
    $oldLang               = $cfg.uiLanguage
    $cfg.vietnameseEnabled = [bool]$swEnabled.IsChecked
    $cfg.method            = if ($segVni.IsChecked) { 1 } elseif ($segViqr.IsChecked) { 2 } else { 0 }
    $cfg.modernTone        = if ($swModern.IsChecked) { 1 } else { 0 }
    $cfg.smartRestore      = [bool]$swSmart.IsChecked
    $cfg.autoCorrect       = [bool]$swAutoCorrect.IsChecked
    $cfg.macroEnabled      = [bool]$swMacro.IsChecked
    $cfg.toggleHotkey      = $hkValues[[Math]::Max(0, $cbHotkey.SelectedIndex)]
    $cfg.remoteMode        = [Math]::Max(0, $cbRemote.SelectedIndex)
    $cfg.autoUpdate        = $true
    $cfg.appearanceMode    = [Math]::Max(0, $cbTheme.SelectedIndex)
    $cfg.uiLanguage        = if ($cbLang.SelectedIndex -eq 1) { "vi" } elseif ($cbLang.SelectedIndex -eq 2) { "en" } else { "auto" }
    if (Test-Path $cfgPath) { Copy-Item -Path $cfgPath -Destination $bakPath -Force -ErrorAction SilentlyContinue }
    $jsonOut = $cfg | ConvertTo-Json -Depth 4
    [System.IO.File]::WriteAllText($cfgPath, $jsonOut, [System.Text.UTF8Encoding]::new($false))
    # Instant hot-reload into live VnKey.exe tray process (WM_COMMAND = 0x0111, IDM_RELOAD = 1008)
    try {
        $trayHwnd = [VnKeyDpi]::FindWindowW("EVTrayWindowClass", $null)
        if ($trayHwnd -ne [IntPtr]::Zero) {
            [void][VnKeyDpi]::PostMessageW($trayHwnd, 0x0111, [IntPtr]1008, [IntPtr]::Zero)
        }
    } catch {}
    $lblStatus.Text = T "✓ Đã lưu & áp dụng tức thì." "✓ Saved & applied instantly."
    if ($oldAppearance -ne $cfg.appearanceMode -or $oldLang -ne $cfg.uiLanguage) {
        Start-Process powershell.exe -WindowStyle Hidden -ArgumentList @("-STA", "-NoProfile", "-WindowStyle", "Hidden", "-ExecutionPolicy", "Bypass", "-File", $PSCommandPath)
        $win.Close()
    }
})

[void]$win.ShowDialog()
