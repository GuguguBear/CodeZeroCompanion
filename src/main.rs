#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, OnceLock, RwLock};
use std::time::{Duration, Instant};

use chrono::{DateTime, Local};
use eframe::egui::{
    self, Align, Align2, Color32, FontData, FontDefinitions, FontFamily, FontId, Layout, Pos2, Rect,
    RichText, Sense, Stroke, TextureHandle, TextureOptions, Vec2, ViewportCommand,
};
use eframe::egui::viewport::ResizeDirection;
use global_hotkey::{
    hotkey::{Code, HotKey, Modifiers},
    GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState,
};
use regex::Regex;
use sha2::{Digest, Sha256};
use serde::{Deserialize, Serialize};

mod neural_ui;

const BG: Color32 = Color32::from_rgb(5, 6, 7);
const BG_DEEP: Color32 = Color32::from_rgb(3, 3, 4);
const PANEL: Color32 = Color32::from_rgb(10, 10, 11);
const PANEL_2: Color32 = Color32::from_rgb(15, 15, 16);
const ELEVATED: Color32 = Color32::from_rgb(22, 22, 23);
const INK: Color32 = Color32::from_rgb(246, 246, 246);
const INK_SOFT: Color32 = Color32::from_rgb(210, 210, 210);
const MUTED: Color32 = Color32::from_rgb(146, 146, 146);
const FAINT: Color32 = Color32::from_rgb(94, 94, 96);
const LINE: Color32 = Color32::from_rgba_premultiplied(33, 33, 34, 40);
const LINE_STRONG: Color32 = Color32::from_rgba_premultiplied(64, 64, 66, 74);
const MINT: Color32 = Color32::from_rgb(119, 244, 212);
const MINT_DIM: Color32 = Color32::from_rgb(60, 185, 160);
const MINT_FAINT: Color32 = Color32::from_rgba_premultiplied(12, 25, 22, 26);
const SIGNAL: Color32 = Color32::from_rgb(255, 90, 54);
const SIGNAL_BRIGHT: Color32 = Color32::from_rgb(255, 122, 88);
const AMBER: Color32 = Color32::from_rgb(255, 196, 107);
const GRID: Color32 = Color32::from_rgba_premultiplied(5, 6, 6, 8);
const CYAN: Color32 = Color32::from_rgb(126, 214, 235);
const STEEL: Color32 = Color32::from_rgb(184, 202, 201);
const HAZARD: Color32 = Color32::from_rgb(222, 183, 91);
const PANEL_DEEP: Color32 = Color32::from_rgb(7, 7, 8);
const MIN_WINDOW_WIDTH: f32 = 1024.0;
const MIN_WINDOW_HEIGHT: f32 = 768.0;

// ---------------------------------------------------------------------------
// Local audio cues
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SoundCue {
    Incoming,
    Good,
    Warn,
}

static CUE_INCOMING: OnceLock<Vec<u8>> = OnceLock::new();
static CUE_GOOD: OnceLock<Vec<u8>> = OnceLock::new();
static CUE_WARN: OnceLock<Vec<u8>> = OnceLock::new();

fn cue_wav(cue: SoundCue) -> &'static [u8] {
    let slot = match cue {
        SoundCue::Incoming => &CUE_INCOMING,
        SoundCue::Good => &CUE_GOOD,
        SoundCue::Warn => &CUE_WARN,
    };
    slot.get_or_init(|| match cue {
        SoundCue::Incoming => tone_wav(&[(740.0, 0.10, 0.16), (0.0, 0.035, 0.0), (740.0, 0.10, 0.16), (0.0, 0.035, 0.0), (988.0, 0.16, 0.18)]),
        SoundCue::Good => tone_wav(&[(523.25, 0.09, 0.13), (0.0, 0.025, 0.0), (659.25, 0.09, 0.13), (0.0, 0.025, 0.0), (783.99, 0.16, 0.14)]),
        SoundCue::Warn => tone_wav(&[(220.0, 0.16, 0.16), (0.0, 0.045, 0.0), (174.61, 0.20, 0.15)]),
    })
}

fn tone_wav(segments: &[(f32, f32, f32)]) -> Vec<u8> {
    const RATE: u32 = 44_100;
    let mut samples = Vec::<i16>::new();
    for &(freq, seconds, gain) in segments {
        let count = (seconds * RATE as f32) as usize;
        for index in 0..count {
            let t = index as f32 / RATE as f32;
            let envelope = if freq <= 0.0 {
                0.0
            } else {
                let attack = (t / 0.006).min(1.0);
                let release = ((seconds - t) / 0.035).min(1.0);
                attack.min(release).max(0.0)
            };
            let value = if freq <= 0.0 {
                0.0
            } else {
                (t * freq * std::f32::consts::TAU).sin() * gain * envelope
            };
            samples.push((value.clamp(-1.0, 1.0) * i16::MAX as f32 * 0.8) as i16);
        }
    }
    let data_len = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for sample in samples {
        out.extend_from_slice(&sample.to_le_bytes());
    }
    out
}

#[cfg(target_os = "windows")]
#[link(name = "winmm")]
extern "system" {
    fn PlaySoundW(sound: *const u16, module: isize, flags: u32) -> i32;
}

fn play_sound(cue: SoundCue) {
    #[cfg(target_os = "windows")]
    {
        const SND_ASYNC: u32 = 0x0001;
        const SND_NODEFAULT: u32 = 0x0002;
        const SND_MEMORY: u32 = 0x0004;
        let bytes = cue_wav(cue);
        unsafe {
            let _ = PlaySoundW(bytes.as_ptr() as *const u16, 0, SND_ASYNC | SND_NODEFAULT | SND_MEMORY);
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = cue;
    }
}


fn speak_text(text: &str, volume: u8, rate: i32, voice_name: &str) {
    #[cfg(target_os = "windows")]
    {
        let escaped_text = text.replace('\'', "''");
        let escaped_voice = voice_name.replace('\'', "''");
        let mut script = String::from(
            "Add-Type -AssemblyName System.Speech; $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; ",
        );
        script.push_str(&format!("$s.Volume = {}; $s.Rate = {}; ", volume.min(100), rate.clamp(-10, 10)));
        if escaped_voice.trim().is_empty() {
            script.push_str("$v = $s.GetInstalledVoices() | Where-Object { $_.Enabled -and $_.VoiceInfo.Culture.Name -like 'zh*' } | Select-Object -First 1; if ($v) { $s.SelectVoice($v.VoiceInfo.Name) }; ");
        } else {
            script.push_str(&format!("try {{ $s.SelectVoice('{}') }} catch {{}}; ", escaped_voice));
        }
        script.push_str(&format!("$s.Speak('{}')", escaped_text));
        std::thread::spawn(move || {
            let mut command = std::process::Command::new("powershell.exe");
            command.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", &script]);
            #[cfg(target_os = "windows")]
            {
                use std::os::windows::process::CommandExt;
                command.creation_flags(0x0800_0000);
            }
            let _ = command.spawn();
        });
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (text, volume, rate, voice_name);
    }
}



#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
enum ThemeKind {
    AcidGreen,
    AcidOrange,
    Amber,
    Ice,
    #[default]
    Minimal,
    Violet,
    Crimson,
    Blueprint,
    Brass,
    Verdant,
    Neon,
    Phosphor,
}

impl ThemeKind {
    const ALL: [ThemeKind; 12] = [
        ThemeKind::Minimal,
        ThemeKind::AcidGreen,
        ThemeKind::AcidOrange,
        ThemeKind::Ice,
        ThemeKind::Amber,
        ThemeKind::Violet,
        ThemeKind::Crimson,
        ThemeKind::Blueprint,
        ThemeKind::Brass,
        ThemeKind::Verdant,
        ThemeKind::Neon,
        ThemeKind::Phosphor,
    ];

    fn label(self) -> &'static str {
        match self {
            ThemeKind::AcidGreen => "神经绿",
            ThemeKind::AcidOrange => "余烬橙",
            ThemeKind::Amber => "琥珀",
            ThemeKind::Ice => "冰川蓝",
            ThemeKind::Minimal => "黑曜极简",
            ThemeKind::Violet => "极光紫",
            ThemeKind::Crimson => "赤潮警戒",
            ThemeKind::Blueprint => "工程蓝图",
            ThemeKind::Brass => "黄铜航运",
            ThemeKind::Verdant => "苔原生物",
            ThemeKind::Neon => "霓虹脉冲",
            ThemeKind::Phosphor => "磷光 CRT",
        }
    }
    fn short(self) -> &'static str {
        match self {
            ThemeKind::AcidGreen => "神经",
            ThemeKind::AcidOrange => "余烬",
            ThemeKind::Amber => "琥珀",
            ThemeKind::Ice => "冰川",
            ThemeKind::Minimal => "极简",
            ThemeKind::Violet => "极光",
            ThemeKind::Crimson => "赤潮",
            ThemeKind::Blueprint => "蓝图",
            ThemeKind::Brass => "黄铜",
            ThemeKind::Verdant => "苔原",
            ThemeKind::Neon => "霓虹",
            ThemeKind::Phosphor => "磷光",
        }
    }
    fn feature(self) -> &'static str {
        match self {
            ThemeKind::AcidGreen => "LIVING CIRCUIT / 活体回路",
            ThemeKind::AcidOrange => "RISING EMBER / 上升火星",
            ThemeKind::Amber => "WARM DUST / 琥珀尘埃",
            ThemeKind::Ice => "FROSTED GLASS / 毛玻璃霜",
            ThemeKind::Minimal => "PURE INSTRUMENT / 纯仪器",
            ThemeKind::Violet => "AURORA VEIL / 极光帷幕",
            ThemeKind::Crimson => "HAZARD DECK / 警戒甲板",
            ThemeKind::Blueprint => "DRAFTING GRID / 制图网格",
            ThemeKind::Brass => "ART DECO / 黄铜装饰",
            ThemeKind::Verdant => "BIO CONTOUR / 生物轮廓",
            ThemeKind::Neon => "CHROMA PULSE / 霓虹脉冲",
            ThemeKind::Phosphor => "PHOSPHOR BURN / 磷光残影",
        }
    }
    fn description(self) -> &'static str {
        match self {
            ThemeKind::AcidGreen => "冷绿神经场、丝线与活体虹膜。",
            ThemeKind::AcidOrange => "暖橙火星、低照度舱内与热浪。",
            ThemeKind::Amber => "旧式琥珀终端、暖色尘埃与金色仪表。",
            ThemeKind::Ice => "霜蓝光学层、冷光与半透明玻璃。",
            ThemeKind::Minimal => "只留下结构、文字与最少的信号。",
            ThemeKind::Violet => "紫绿极光、远处星云与缓慢流动的帷幕。",
            ThemeKind::Crimson => "黑红警戒、斜纹边界与高对比告警。",
            ThemeKind::Blueprint => "工程蓝纸、密集网格与测量标记。",
            ThemeKind::Brass => "黄铜边框、装饰弧线与复古航运厅。",
            ThemeKind::Verdant => "苔绿呼吸、生物荧光与有机轮廓。",
            ThemeKind::Neon => "洋红青蓝、扫描线与高饱和脉冲。",
            ThemeKind::Phosphor => "琥珀绿 CRT、扫描线与磷光残影。",
        }
    }
    fn next(self) -> Self {
        let index = Self::ALL.iter().position(|kind| *kind == self).unwrap_or(0);
        Self::ALL[(index + 1) % Self::ALL.len()]
    }
}

#[derive(Clone, Copy)]
struct Palette {
    bg: Color32,
    panel: Color32,
    panel_2: Color32,
    line: Color32,
    faint: Color32,
    ink: Color32,
    ink_soft: Color32,
    muted: Color32,
    accent: Color32,
    accent_dim: Color32,
    accent_faint: Color32,
    amber: Color32,
    cyan: Color32,
    hazard: Color32,
    glow: Color32,
}

fn palette_for(kind: ThemeKind) -> Palette {
    let (bg, panel, panel_2, line, faint, ink, ink_soft, muted, accent, accent_dim, amber, cyan, hazard, glow) = match kind {
        ThemeKind::AcidGreen => (
            Color32::from_rgb(3, 8, 10), Color32::from_rgb(4, 11, 12), Color32::from_rgb(7, 15, 17),
            Color32::from_rgba_unmultiplied(119, 244, 212, 24), Color32::from_rgb(66, 77, 75),
            Color32::from_rgb(239, 248, 244), Color32::from_rgb(207, 226, 220), Color32::from_rgb(126, 144, 141),
            Color32::from_rgb(119, 244, 212), Color32::from_rgb(60, 185, 160), Color32::from_rgb(255, 196, 107),
            Color32::from_rgb(126, 214, 235), Color32::from_rgb(255, 106, 72), Color32::from_rgba_premultiplied(55, 170, 145, 46),
        ),
        ThemeKind::AcidOrange => (
            Color32::from_rgb(13, 6, 4), Color32::from_rgb(18, 9, 5), Color32::from_rgb(27, 14, 8),
            Color32::from_rgba_unmultiplied(255, 150, 90, 24), Color32::from_rgb(114, 81, 66),
            Color32::from_rgb(255, 240, 224), Color32::from_rgb(234, 210, 188), Color32::from_rgb(173, 127, 101),
            Color32::from_rgb(255, 122, 60), Color32::from_rgb(185, 74, 37), Color32::from_rgb(255, 209, 102),
            Color32::from_rgb(255, 179, 138), Color32::from_rgb(255, 76, 62), Color32::from_rgba_premultiplied(190, 80, 30, 46),
        ),
        ThemeKind::Amber => (
            Color32::from_rgb(12, 9, 4), Color32::from_rgb(17, 13, 6), Color32::from_rgb(25, 19, 9),
            Color32::from_rgba_unmultiplied(255, 207, 112, 24), Color32::from_rgb(112, 92, 58),
            Color32::from_rgb(255, 242, 205), Color32::from_rgb(232, 211, 165), Color32::from_rgb(172, 142, 91),
            Color32::from_rgb(255, 193, 92), Color32::from_rgb(183, 132, 47), Color32::from_rgb(255, 216, 154),
            Color32::from_rgb(255, 224, 168), Color32::from_rgb(255, 146, 72), Color32::from_rgba_premultiplied(190, 140, 40, 46),
        ),
        ThemeKind::Ice => (
            Color32::from_rgb(4, 12, 18), Color32::from_rgb(6, 18, 26), Color32::from_rgb(9, 26, 37),
            Color32::from_rgba_unmultiplied(157, 231, 255, 26), Color32::from_rgb(83, 115, 129),
            Color32::from_rgb(239, 251, 255), Color32::from_rgb(203, 231, 242), Color32::from_rgb(128, 168, 184),
            Color32::from_rgb(126, 214, 235), Color32::from_rgb(58, 143, 168), Color32::from_rgb(255, 213, 154),
            Color32::from_rgb(184, 242, 255), Color32::from_rgb(255, 123, 108), Color32::from_rgba_premultiplied(60, 150, 180, 46),
        ),
        ThemeKind::Minimal => (
            Color32::from_rgb(7, 7, 8), Color32::from_rgb(11, 11, 12), Color32::from_rgb(16, 16, 18),
            Color32::from_rgba_unmultiplied(230, 230, 230, 22), Color32::from_rgb(92, 92, 95),
            Color32::from_rgb(245, 245, 245), Color32::from_rgb(208, 208, 208), Color32::from_rgb(142, 142, 145),
            Color32::from_rgb(238, 238, 238), Color32::from_rgb(154, 154, 154), Color32::from_rgb(204, 204, 204),
            Color32::from_rgb(245, 245, 245), Color32::from_rgb(220, 220, 220), Color32::from_rgba_premultiplied(0, 0, 0, 0),
        ),
        ThemeKind::Violet => (
            Color32::from_rgb(6, 5, 16), Color32::from_rgb(9, 8, 24), Color32::from_rgb(14, 12, 34),
            Color32::from_rgba_unmultiplied(177, 140, 255, 26), Color32::from_rgb(93, 84, 120),
            Color32::from_rgb(243, 238, 255), Color32::from_rgb(212, 202, 237), Color32::from_rgb(150, 138, 177),
            Color32::from_rgb(177, 140, 255), Color32::from_rgb(105, 82, 170), Color32::from_rgb(125, 255, 221),
            Color32::from_rgb(220, 201, 255), Color32::from_rgb(255, 123, 180), Color32::from_rgba_premultiplied(120, 80, 220, 46),
        ),
        ThemeKind::Crimson => (
            Color32::from_rgb(13, 4, 5), Color32::from_rgb(18, 6, 7), Color32::from_rgb(26, 9, 10),
            Color32::from_rgba_unmultiplied(255, 111, 100, 24), Color32::from_rgb(114, 74, 70),
            Color32::from_rgb(255, 240, 236), Color32::from_rgb(235, 201, 195), Color32::from_rgb(175, 125, 118),
            Color32::from_rgb(255, 91, 85), Color32::from_rgb(170, 49, 48), Color32::from_rgb(255, 188, 142),
            Color32::from_rgb(255, 154, 135), Color32::from_rgb(255, 222, 150), Color32::from_rgba_premultiplied(180, 50, 45, 46),
        ),
        ThemeKind::Blueprint => (
            Color32::from_rgb(3, 12, 24), Color32::from_rgb(5, 18, 34), Color32::from_rgb(7, 25, 46),
            Color32::from_rgba_unmultiplied(132, 200, 255, 28), Color32::from_rgb(82, 112, 135),
            Color32::from_rgb(232, 246, 255), Color32::from_rgb(188, 220, 242), Color32::from_rgb(123, 163, 192),
            Color32::from_rgb(132, 200, 255), Color32::from_rgb(70, 130, 180), Color32::from_rgb(255, 210, 122),
            Color32::from_rgb(141, 233, 255), Color32::from_rgb(255, 132, 110), Color32::from_rgba_premultiplied(60, 120, 190, 42),
        ),
        ThemeKind::Brass => (
            Color32::from_rgb(14, 10, 5), Color32::from_rgb(20, 14, 7), Color32::from_rgb(30, 21, 10),
            Color32::from_rgba_unmultiplied(228, 188, 110, 28), Color32::from_rgb(112, 91, 62),
            Color32::from_rgb(246, 232, 202), Color32::from_rgb(221, 200, 161), Color32::from_rgb(172, 145, 105),
            Color32::from_rgb(228, 188, 110), Color32::from_rgb(145, 111, 55), Color32::from_rgb(201, 211, 161),
            Color32::from_rgb(245, 215, 156), Color32::from_rgb(196, 107, 88), Color32::from_rgba_premultiplied(170, 120, 45, 46),
        ),
        ThemeKind::Verdant => (
            Color32::from_rgb(4, 12, 8), Color32::from_rgb(6, 18, 12), Color32::from_rgb(9, 27, 18),
            Color32::from_rgba_unmultiplied(140, 240, 168, 24), Color32::from_rgb(76, 112, 91),
            Color32::from_rgb(234, 255, 242), Color32::from_rgb(194, 232, 210), Color32::from_rgb(127, 175, 148),
            Color32::from_rgb(140, 240, 168), Color32::from_rgb(79, 169, 120), Color32::from_rgb(211, 255, 158),
            Color32::from_rgb(168, 255, 197), Color32::from_rgb(255, 155, 138), Color32::from_rgba_premultiplied(60, 160, 90, 42),
        ),
        ThemeKind::Neon => (
            Color32::from_rgb(9, 2, 14), Color32::from_rgb(14, 4, 21), Color32::from_rgb(21, 6, 31),
            Color32::from_rgba_unmultiplied(255, 80, 215, 26), Color32::from_rgb(108, 73, 120),
            Color32::from_rgb(255, 240, 255), Color32::from_rgb(232, 200, 242), Color32::from_rgb(173, 120, 187),
            Color32::from_rgb(255, 63, 216), Color32::from_rgb(154, 38, 135), Color32::from_rgb(255, 207, 85),
            Color32::from_rgb(67, 247, 255), Color32::from_rgb(255, 76, 155), Color32::from_rgba_premultiplied(210, 40, 170, 46),
        ),
        ThemeKind::Phosphor => (
            Color32::from_rgb(7, 9, 3), Color32::from_rgb(11, 14, 5), Color32::from_rgb(17, 22, 8),
            Color32::from_rgba_unmultiplied(255, 207, 112, 22), Color32::from_rgb(105, 91, 49),
            Color32::from_rgb(255, 234, 170), Color32::from_rgb(230, 205, 133), Color32::from_rgb(172, 143, 79),
            Color32::from_rgb(255, 207, 112), Color32::from_rgb(142, 111, 45), Color32::from_rgb(182, 255, 154),
            Color32::from_rgb(255, 233, 168), Color32::from_rgb(255, 145, 76), Color32::from_rgba_premultiplied(170, 140, 40, 42),
        ),
    };
    Palette {
        bg, panel, panel_2, line, faint, ink, ink_soft, muted, accent,
        accent_dim, accent_faint: Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 28),
        amber, cyan, hazard, glow,
    }
}

fn theme_bg() -> Color32 { active_palette().bg }
fn theme_panel() -> Color32 { active_palette().panel }
fn theme_panel_2() -> Color32 { active_palette().panel_2 }
fn theme_line() -> Color32 { active_palette().line }
fn theme_faint() -> Color32 { active_palette().faint }
fn theme_ink() -> Color32 { active_palette().ink }
fn theme_ink_soft() -> Color32 { active_palette().ink_soft }
fn theme_muted() -> Color32 { active_palette().muted }
fn theme_accent() -> Color32 { active_palette().accent }
fn theme_amber() -> Color32 { active_palette().amber }
fn theme_hazard() -> Color32 { active_palette().hazard }

static ACTIVE_PALETTE: OnceLock<RwLock<Palette>> = OnceLock::new();
static ACTIVE_THEME: OnceLock<RwLock<ThemeKind>> = OnceLock::new();

#[derive(Clone, Copy, Default)]
struct CustomColors {
    accent: Option<Color32>,
    amber: Option<Color32>,
    bg: Option<Color32>,
    panel: Option<Color32>,
    ink: Option<Color32>,
}

static CUSTOM_COLORS: OnceLock<RwLock<CustomColors>> = OnceLock::new();

fn custom_colors() -> CustomColors {
    *CUSTOM_COLORS.get_or_init(|| RwLock::new(CustomColors::default()))
        .read()
        .unwrap_or_else(|poison| poison.into_inner())
}

fn set_custom_colors(colors: CustomColors) {
    let cell = CUSTOM_COLORS.get_or_init(|| RwLock::new(CustomColors::default()));
    if let Ok(mut current) = cell.write() { *current = colors; }
}

fn apply_custom_colors(mut palette: Palette) -> Palette {
    let custom = custom_colors();
    if let Some(color) = custom.accent {
        palette.accent = color;
        palette.accent_dim = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 125);
        palette.accent_faint = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 42);
    }
    if let Some(color) = custom.amber { palette.amber = color; }
    if let Some(color) = custom.bg { palette.bg = color; }
    if let Some(color) = custom.panel { palette.panel = color; palette.panel_2 = color; }
    if let Some(color) = custom.ink { palette.ink = color; palette.ink_soft = color; }
    palette
}

fn parse_hex_color(value: &str) -> Option<Color32> {
    let raw = value.trim().trim_start_matches('#');
    if raw.len() != 6 { return None; }
    let r = u8::from_str_radix(&raw[0..2], 16).ok()?;
    let g = u8::from_str_radix(&raw[2..4], 16).ok()?;
    let b = u8::from_str_radix(&raw[4..6], 16).ok()?;
    Some(Color32::from_rgb(r, g, b))
}

fn apply_custom_colors_from_config(config: &Config) {
    set_custom_colors(CustomColors {
        accent: parse_hex_color(&config.accent_hex),
        amber: parse_hex_color(&config.amber_hex),
        bg: parse_hex_color(&config.bg_hex),
        panel: parse_hex_color(&config.panel_hex),
        ink: parse_hex_color(&config.ink_hex),
    });
}

static UI_DENSITY_BP: AtomicU32 = AtomicU32::new(100);
fn ui_density() -> f32 { UI_DENSITY_BP.load(Ordering::Relaxed) as f32 / 100.0 }
fn set_global_density(value: f32) { UI_DENSITY_BP.store((clamp_density(value) * 100.0).round() as u32, Ordering::Relaxed); }

fn active_palette() -> Palette {
    let base = *ACTIVE_PALETTE.get_or_init(|| RwLock::new(palette_for(ThemeKind::Minimal)))
        .read()
        .unwrap_or_else(|poison| poison.into_inner());
    apply_custom_colors(base)
}

fn set_active_palette(kind: ThemeKind) {
    let cell = ACTIVE_PALETTE.get_or_init(|| RwLock::new(palette_for(kind)));
    if let Ok(mut palette) = cell.write() {
        *palette = palette_for(kind);
    }
    let theme_cell = ACTIVE_THEME.get_or_init(|| RwLock::new(kind));
    if let Ok(mut theme) = theme_cell.write() {
        *theme = kind;
    }
}

fn active_theme() -> ThemeKind {
    *ACTIVE_THEME.get_or_init(|| RwLock::new(ThemeKind::Minimal))
        .read()
        .unwrap_or_else(|poison| poison.into_inner())
}

fn is_minimal() -> bool {
    active_theme() == ThemeKind::Minimal
}

fn rail_fill() -> Color32 {
    if is_minimal() { Color32::from_rgba_unmultiplied(7, 7, 8, 240) } else { Color32::from_rgba_unmultiplied(3, 7, 9, 178) }
}

fn console_fill() -> Color32 {
    if is_minimal() { Color32::from_rgba_unmultiplied(5, 5, 6, 0) } else { Color32::from_rgba_unmultiplied(3, 7, 9, 62) }
}

fn modal_fill() -> Color32 {
    if is_minimal() { Color32::from_rgba_unmultiplied(11, 11, 12, 252) } else { Color32::from_rgba_unmultiplied(5, 12, 15, 250) }
}


static FONT_SCALE_BP: AtomicU32 = AtomicU32::new(100);

fn font_scale() -> f32 {
    FONT_SCALE_BP.load(Ordering::Relaxed) as f32 / 100.0
}

fn set_global_font_scale(scale: f32) {
    FONT_SCALE_BP.store((scale.clamp(1.0, 1.25) * 100.0).round() as u32, Ordering::Relaxed);
}

fn accent() -> Color32 { active_palette().accent }
fn accent_dim() -> Color32 { active_palette().accent_dim }
fn accent_faint() -> Color32 { active_palette().accent_faint }
fn amber() -> Color32 { active_palette().amber }
fn cyan() -> Color32 { active_palette().cyan }
fn hazard() -> Color32 { active_palette().hazard }
fn glow() -> Color32 { active_palette().glow }

fn danger() -> Color32 {
    if is_minimal() { Color32::from_rgb(238, 238, 238) } else { SIGNAL }
}

fn danger_bright() -> Color32 {
    if is_minimal() { Color32::from_rgb(255, 255, 255) } else { SIGNAL_BRIGHT }
}

const SITE_URL: &str = "https://cz.cltbbs.com";
const LIVE_LOG: &str = r"C:\Program Files\Roberts Space Industries\StarCitizen\LIVE\Game.log";
const PTU_LOG: &str = r"C:\Program Files\Roberts Space Industries\StarCitizen\PTU\Game.log";

// ---------------------------------------------------------------------------
// Configuration
// ---------------------------------------------------------------------------

#[derive(Clone, Serialize, Deserialize)]
struct Config {
    log_path: String,
    server_url: String,
    device_token: String,
    auto_detect: bool,
    #[serde(default = "default_font_scale")]
    font_scale: f32,
    #[serde(default)]
    theme: ThemeKind,
    #[serde(default)]
    companion_token: String,
    #[serde(default)]
    auto_start: bool,
    #[serde(default = "default_true")]
    sound_enabled: bool,
    #[serde(default)]
    window_size: Option<[f32; 2]>,
    #[serde(default)]
    window_pos: Option<[f32; 2]>,
    #[serde(default)]
    window_maximized: bool,
    #[serde(default)]
    window_fullscreen: bool,
    #[serde(default = "default_true")]
    neural_ui: bool,
    #[serde(default = "default_true")]
    auto_update: bool,
    #[serde(default = "default_true")]
    cinematic: bool,
    #[serde(default = "default_true")]
    voice_enabled: bool,
    #[serde(default = "default_volume")]
    voice_volume: u8,
    #[serde(default)]
    voice_rate: i32,
    #[serde(default)]
    voice_name: String,
    #[serde(default = "default_true")]
    alerts_enabled: bool,
    #[serde(default)]
    alert_style: u8,
    #[serde(default = "default_density")]
    density: f32,
    #[serde(default)]
    accent_hex: String,
    #[serde(default)]
    amber_hex: String,
    #[serde(default)]
    bg_hex: String,
    #[serde(default)]
    panel_hex: String,
    #[serde(default)]
    ink_hex: String,
}

fn default_true() -> bool { true }
fn default_volume() -> u8 { 80 }
fn default_density() -> f32 { 1.0 }

fn default_font_scale() -> f32 { 1.0 }
fn clamp_font_scale(value: f32) -> f32 {
    ((value * 100.0).round() / 100.0).clamp(1.0, 1.25)
}
fn clamp_density(value: f32) -> f32 {
    ((value * 100.0).round() / 100.0).clamp(0.85, 1.15)
}

impl Default for Config {
    fn default() -> Self {
        Self {
            log_path: detect_log_path(),
            server_url: SITE_URL.to_owned(),
            device_token: String::new(),
            auto_detect: true,
            font_scale: 1.0,
            theme: ThemeKind::Minimal,
            companion_token: String::new(),
            auto_start: false,
            sound_enabled: true,
            window_size: None,
            window_pos: None,
            window_maximized: false,
            window_fullscreen: false,
            neural_ui: true,
            auto_update: true,
            cinematic: true,
            voice_enabled: true,
            voice_volume: 80,
            voice_rate: 0,
            voice_name: String::new(),
            alerts_enabled: true,
            alert_style: 0,
            density: 1.0,
            accent_hex: String::new(),
            amber_hex: String::new(),
            bg_hex: String::new(),
            panel_hex: String::new(),
            ink_hex: String::new(),
        }
    }
}

fn config_dir() -> PathBuf {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("CodeZeroCompanion")
}

fn config_path() -> PathBuf {
    config_dir().join("config.json")
}

fn local_config_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .map(|path| path.join("CodeZeroCompanion"))
        .unwrap_or_else(config_dir)
}

fn exe_dir() -> Option<PathBuf> {
    std::env::current_exe().ok().and_then(|path| path.parent().map(Path::to_path_buf))
}

fn fallback_config_path() -> Option<PathBuf> {
    exe_dir().map(|dir| dir.join("CodeZeroCompanion.json"))
}

fn token_paths() -> Vec<PathBuf> {
    let mut paths = vec![config_dir().join("token.dat"), local_config_dir().join("token.dat")];
    if let Some(dir) = exe_dir() {
        paths.push(dir.join("CodeZeroCompanion.token"));
    }
    let mut unique = Vec::new();
    for path in paths {
        if !unique.contains(&path) { unique.push(path); }
    }
    unique
}

fn load_token_file() -> Option<String> {
    for path in token_paths() {
        if let Ok(text) = fs::read_to_string(path) {
            let token = text.trim();
            if !token.is_empty() {
                return Some(token.to_owned());
            }
        }
    }
    None
}

fn save_token_file(token: &str) -> Result<(), String> {
    let token = token.trim();
    if token.is_empty() { return Ok(()); }
    let mut errors = Vec::new();
    let mut saved = false;
    for path in token_paths() {
        let Some(parent) = path.parent() else { continue };
        if let Err(error) = fs::create_dir_all(parent) {
            errors.push(format!("{}: {error}", parent.display()));
            continue;
        }
        let tmp = path.with_extension("tmp");
        if let Err(error) = fs::write(&tmp, token) {
            errors.push(format!("{}: {error}", path.display()));
            continue;
        }
        if fs::rename(&tmp, &path).is_err() {
            let _ = fs::copy(&tmp, &path);
            let _ = fs::remove_file(&tmp);
        }
        match fs::read_to_string(&path) {
            Ok(read_back) if read_back.trim() == token => saved = true,
            Ok(_) => errors.push(format!("{}: 写入后校验不一致", path.display())),
            Err(error) => errors.push(format!("{}: {error}", path.display())),
        }
    }
    if saved { Ok(()) } else { Err(errors.join("; ")) }
}

fn write_text_file(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, text)?;
    match fs::rename(&tmp, path) {
        Ok(()) => Ok(()),
        Err(_) => {
            let result = fs::write(path, text);
            let _ = fs::remove_file(&tmp);
            result
        }
    }
}

fn write_config_file(text: &str) -> std::io::Result<()> {
    match write_text_file(&config_path(), text) {
        Ok(()) => Ok(()),
        Err(primary_error) => {
            if let Some(fallback) = fallback_config_path() {
                write_text_file(&fallback, text).map_err(|fallback_error| {
                    std::io::Error::new(primary_error.kind(), format!("{}; fallback: {}", primary_error, fallback_error))
                })
            } else {
                Err(primary_error)
            }
        }
    }
}

fn load_config() -> Config {
    let primary = fs::read_to_string(config_path())
        .ok()
        .and_then(|text| serde_json::from_str::<Config>(&text).ok());
    let fallback = fallback_config_path()
        .and_then(|path| fs::read_to_string(path).ok())
        .and_then(|text| serde_json::from_str::<Config>(&text).ok());
    let mut config = match primary {
        Some(mut config) => {
            if config.companion_token.trim().is_empty() {
                if let Some(fallback) = &fallback {
                    if !fallback.companion_token.trim().is_empty() {
                        config.companion_token = fallback.companion_token.clone();
                    }
                }
            }
            config
        }
        None => fallback.unwrap_or_else(Config::default),
    };
    if config.companion_token.trim().is_empty() {
        if let Some(token) = load_token_file() {
            config.companion_token = token;
        }
    }
    if config.log_path.is_empty()
        || (config.auto_detect && !Path::new(&config.log_path).exists())
    {
        config.log_path = detect_log_path();
    }
    config.font_scale = clamp_font_scale(config.font_scale);
    config
}

fn save_config(config: &Config) {
    if let Ok(text) = serde_json::to_string_pretty(config) {
        let _ = write_config_file(&text);
    }
    if !config.companion_token.trim().is_empty() {
        let _ = save_token_file(&config.companion_token);
    }
}
fn autostart_legacy_file() -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA")?;
    Some(PathBuf::from(appdata)
        .join("Microsoft")
        .join("Windows")
        .join("Start Menu")
        .join("Programs")
        .join("Startup")
        .join("CodeZeroCompanion.cmd"))
}

#[cfg(target_os = "windows")]
#[link(name = "advapi32")]
extern "system" {
    fn RegCreateKeyExW(
        hkey: *mut std::ffi::c_void,
        sub_key: *const u16,
        reserved: u32,
        class: *const u16,
        options: u32,
        desired: u32,
        security_attributes: *mut std::ffi::c_void,
        result: *mut *mut std::ffi::c_void,
        disposition: *mut u32,
    ) -> i32;
    fn RegSetValueExW(
        hkey: *mut std::ffi::c_void,
        value_name: *const u16,
        reserved: u32,
        value_type: u32,
        data: *const u8,
        data_len: u32,
    ) -> i32;
    fn RegDeleteValueW(hkey: *mut std::ffi::c_void, value_name: *const u16) -> i32;
    fn RegCloseKey(hkey: *mut std::ffi::c_void) -> i32;
}

#[cfg(target_os = "windows")]
fn native_autostart(enabled: bool) -> Result<(), i32> {
    const HKEY_CURRENT_USER: *mut std::ffi::c_void = -2147483647isize as *mut std::ffi::c_void;
    const KEY_SET_VALUE: u32 = 0x0002;
    const REG_SZ: u32 = 1;
    const ERROR_FILE_NOT_FOUND: i32 = 2;

    let exe = std::env::current_exe().map_err(|_| 2)?;
    let sub_key = wide_string(r"Software\Microsoft\Windows\CurrentVersion\Run");
    let value_name = wide_string("CodeZeroCompanion");
    let mut key: *mut std::ffi::c_void = std::ptr::null_mut();
    let mut disposition = 0u32;
    let status = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            sub_key.as_ptr(),
            0,
            std::ptr::null(),
            0,
            KEY_SET_VALUE,
            std::ptr::null_mut(),
            &mut key,
            &mut disposition,
        )
    };
    if status != 0 {
        return Err(status);
    }

    let result = if enabled {
        let command = format!("\"{}\"", exe.display());
        let data: Vec<u8> = command
            .encode_utf16()
            .flat_map(|unit| unit.to_le_bytes())
            .chain([0, 0])
            .collect();
        let status = unsafe {
            RegSetValueExW(
                key,
                value_name.as_ptr(),
                0,
                REG_SZ,
                data.as_ptr(),
                data.len() as u32,
            )
        };
        if status == 0 { Ok(()) } else { Err(status) }
    } else {
        let status = unsafe { RegDeleteValueW(key, value_name.as_ptr()) };
        if status == 0 || status == ERROR_FILE_NOT_FOUND { Ok(()) } else { Err(status) }
    };

    unsafe {
        RegCloseKey(key);
    }
    result
}

#[cfg(target_os = "windows")]
fn shell_autostart(enabled: bool) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};

    let run_key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    let mut command = Command::new("reg.exe");
    if enabled {
        let exe = std::env::current_exe().map_err(|error| format!("无法定位程序路径：{error}"))?;
        let value = format!("\"{}\"", exe.display());
        command.args(["add", run_key, "/v", "CodeZeroCompanion", "/t", "REG_SZ", "/d", &value, "/f"]);
    } else {
        command.args(["delete", run_key, "/v", "CodeZeroCompanion", "/f"]);
    }
    let output = command
        .creation_flags(0x0800_0000)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(|error| format!("无法启动注册表工具：{error}"))?;
    if enabled && !output.status.success() {
        return Err(format!("reg.exe 退出码 {:?}", output.status.code()));
    }
    if !enabled && !output.status.success() && output.status.code() != Some(1) {
        return Err(format!("reg.exe 退出码 {:?}", output.status.code()));
    }
    Ok(())
}

fn apply_autostart(enabled: bool) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let native_error = native_autostart(enabled).err();
        if native_error.is_none() {
            if let Some(legacy) = autostart_legacy_file() {
                let _ = fs::remove_file(legacy);
            }
            return Ok(());
        }
        let shell_error = shell_autostart(enabled).err();
        if shell_error.is_none() {
            if let Some(legacy) = autostart_legacy_file() {
                let _ = fs::remove_file(legacy);
            }
            return Ok(());
        }
        return Err(format!(
            "无法写入当前用户启动项（注册表错误 {}；{}）。请检查安全软件或组策略，也可以在 Windows 设置 → 应用 → 启动 中手动启用。",
            native_error.unwrap_or(-1),
            shell_error.unwrap_or_else(|| "reg.exe 未返回错误".to_owned())
        ));
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = enabled;
        Err("当前系统不支持 Windows 自启动。".to_owned())
    }
}

fn detect_log_path() -> String {
    let mut candidates = [LIVE_LOG, PTU_LOG]
        .iter()
        .filter_map(|path| {
            let metadata = fs::metadata(path).ok()?;
            let modified = metadata.modified().ok()?;
            Some((modified, *path))
        })
        .collect::<Vec<_>>();
    candidates.sort_by(|a, b| b.0.cmp(&a.0));
    candidates
        .first()
        .map(|(_, path)| path.to_string())
        .unwrap_or_else(|| LIVE_LOG.to_owned())
}

fn shorten_path(path: &str) -> String {
    let clean = path.replace('\\', " / ");
    if clean.chars().count() <= 48 {
        return clean;
    }
    let mut parts = Path::new(path)
        .components()
        .rev()
        .take(3)
        .map(|part| part.as_os_str().to_string_lossy().to_string())
        .collect::<Vec<_>>();
    parts.reverse();
    format!("… / {}", parts.join(" / "))
}

// ---------------------------------------------------------------------------
// Log watcher
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
enum LogKind {
    Player,
    Status,
    Spawn,
    Downed,
    Dead,
    Medbed,
    ShipDestroyed,
    Notice,
}

#[derive(Clone, Debug)]
struct LogMsg {
    kind: LogKind,
    text: String,
}

struct Watcher {
    stop: Arc<AtomicBool>,
    rx: Receiver<LogMsg>,
    path: PathBuf,
}

impl Watcher {
    fn spawn(path: String) -> Self {
        let (tx, rx) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let thread_stop = stop.clone();
        let thread_path = PathBuf::from(path.clone());
        std::thread::spawn(move || watch_loop(thread_path, tx, thread_stop));
        Self {
            stop,
            rx,
            path: PathBuf::from(path),
        }
    }

    fn try_recv(&self) -> Option<LogMsg> {
        self.rx.try_recv().ok()
    }
}

impl Drop for Watcher {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

static NICK_RE: OnceLock<Regex> = OnceLock::new();

fn nick_regex() -> &'static Regex {
    NICK_RE.get_or_init(|| {
        Regex::new(r#"nickname="([^"]+)"\s+playerGEID=(\d+)"#).expect("valid nickname regex")
    })
}

fn scan_identity(text: &str, tx: &Sender<LogMsg>) {
    if let Some(captures) = nick_regex().captures(text) {
        let handle = captures.get(1).map(|m| m.as_str()).unwrap_or("unknown");
        let geid = captures.get(2).map(|m| m.as_str()).unwrap_or("");
        let _ = tx.send(LogMsg {
            kind: LogKind::Player,
            text: format!("{}|{}", handle, geid),
        });
    }
}

fn full_line_is_interesting(line: &str) -> bool {
    line.contains("Spawned!")
        || line.contains("Incapacitated")
        || line.contains("Injury Detected")
        || line.contains("ActorState")
        || line.contains("Vehicle Destroyed")
        || line.contains("MED BED HEAL")
        || line.contains("医疗床")
        || line.contains("倒地")
        || line.contains("昏迷")
}

fn process_log_line(line: &str, tx: &Sender<LogMsg>) {
    if line.is_empty() {
        return;
    }
    if line.contains("nickname=") {
        scan_identity(line, tx);
    }
    if !full_line_is_interesting(line) {
        return;
    }
    let clean: String = line.chars().take(320).collect();
    let kind = if line.contains("Spawned!") {
        LogKind::Spawn
    } else if line.contains("Incapacitated") || line.contains("倒地") || line.contains("昏迷") {
        LogKind::Downed
    } else if line.contains("ActorState") && line.contains("Dead") {
        LogKind::Dead
    } else if line.contains("MED BED HEAL") || line.contains("医疗床") {
        LogKind::Medbed
    } else if line.contains("Vehicle Destroyed") {
        LogKind::ShipDestroyed
    } else {
        LogKind::Notice
    };
    let _ = tx.send(LogMsg { kind, text: clean });
}

fn watch_loop(path: PathBuf, tx: Sender<LogMsg>, stop: Arc<AtomicBool>) {
    let mut offset = 0_u64;
    let mut first_scan = true;
    let mut buffer = String::new();
    let mut last_status = String::new();
    while !stop.load(Ordering::Relaxed) {
        let metadata = match fs::metadata(&path) {
            Ok(metadata) => metadata,
            Err(error) => {
                let status = format!("missing|{}", error.kind());
                if status != last_status {
                    last_status = status.clone();
                    let _ = tx.send(LogMsg {
                        kind: LogKind::Status,
                        text: status,
                    });
                }
                std::thread::sleep(Duration::from_millis(700));
                continue;
            }
        };
        let length = metadata.len();
        let status = format!("online|{}|{}", length, path.display());
        if status != last_status {
            last_status = status.clone();
            let _ = tx.send(LogMsg {
                kind: LogKind::Status,
                text: status,
            });
        }
        if first_scan {
            if let Ok(mut file) = File::open(&path) {
                let limit = length.min(4 * 1024 * 1024) as usize;
                let mut head = vec![0_u8; limit];
                let _ = file.read(&mut head);
                scan_identity(&String::from_utf8_lossy(&head), &tx);
            }
            offset = length;
            first_scan = false;
        }
        if length < offset {
            offset = 0;
            buffer.clear();
        }
        if length > offset {
            let read_len = (length - offset).min(2 * 1024 * 1024);
            if let Ok(mut file) = File::open(&path) {
                if file.seek(SeekFrom::Start(offset)).is_ok() {
                    let mut chunk = vec![0_u8; read_len as usize];
                    if let Ok(read) = file.read(&mut chunk) {
                        chunk.truncate(read);
                        offset += read as u64;
                        buffer.push_str(&String::from_utf8_lossy(&chunk));
                        let mut lines = buffer.split('\n').collect::<Vec<_>>();
                        let tail = lines.pop().unwrap_or("").to_owned();
                        for line in lines {
                            process_log_line(line.trim_end_matches('\r'), &tx);
                        }
                        buffer = tail;
                    }
                }
            }
        }
        std::thread::sleep(Duration::from_millis(320));
    }
}

// ---------------------------------------------------------------------------
// UI state
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Standby,
    Linked,
    Downed,
    Safe,
    Suppressed,
    Dead,
}

impl Phase {
    fn zh(self) -> &'static str {
        match self {
            Phase::Standby => "待命",
            Phase::Linked => "链路在线",
            Phase::Downed => "倒地确认",
            Phase::Safe => "已恢复",
            Phase::Suppressed => "主动重生",
            Phase::Dead => "检测到死亡",
        }
    }

    fn en(self) -> &'static str {
        match self {
            Phase::Standby => "待命",
            Phase::Linked => "链路在线",
            Phase::Downed => "倒地确认",
            Phase::Safe => "已恢复",
            Phase::Suppressed => "已抑制",
            Phase::Dead => "检测到死亡",
        }
    }

    fn color(self) -> Color32 {
        match self {
            Phase::Standby | Phase::Linked | Phase::Safe => accent(),
            Phase::Downed => danger(),
            Phase::Suppressed | Phase::Dead => amber(),
        }
    }
}

#[derive(Clone, Copy)]
enum EventLevel {
    Info,
    Good,
    Warn,
    Signal,
}

impl EventLevel {
    fn color(self) -> Color32 {
        match self {
            EventLevel::Info => MUTED,
            EventLevel::Good => accent(),
            EventLevel::Warn => amber(),
            EventLevel::Signal => danger(),
        }
    }

    fn tag(self) -> &'static str {
        match self {
            EventLevel::Info => "信息",
            EventLevel::Good => "链路",
            EventLevel::Warn => "警告",
            EventLevel::Signal => "警报",
        }
    }
}

#[derive(Clone)]
struct UiEvent {
    at: DateTime<Local>,
    level: EventLevel,
    text: String,
}

struct HotkeyState {
    manager: Option<GlobalHotKeyManager>,
    down: u32,
    safe: u32,
    suppress: u32,
    down_label: String,
    safe_label: String,
    suppress_label: String,
    error: Option<String>,
}

fn register_first(
    manager: &GlobalHotKeyManager,
    candidates: &[(Modifiers, Code, &'static str)],
    errors: &mut Vec<String>,
) -> (u32, String) {
    for (modifiers, code, label) in candidates {
        let hotkey = HotKey::new(Some(*modifiers), *code);
        match manager.register(hotkey) {
            Ok(()) => return (hotkey.id(), (*label).to_owned()),
            Err(error) => errors.push(format!("{}: {}", label, error)),
        }
    }
    (0, "未绑定".to_owned())
}

impl HotkeyState {
    fn new() -> Self {
        match GlobalHotKeyManager::new() {
            Ok(manager) => {
                let mut errors = Vec::new();
                let (down, down_label) = register_first(
                    &manager,
                    &[
                        (
                            Modifiers::CONTROL | Modifiers::ALT,
                            Code::KeyD,
                            "Ctrl+Alt+D",
                        ),
                        (
                            Modifiers::CONTROL | Modifiers::SHIFT,
                            Code::KeyD,
                            "Ctrl+Shift+D",
                        ),
                    ],
                    &mut errors,
                );
                let (safe, safe_label) = register_first(
                    &manager,
                    &[
                        (
                            Modifiers::CONTROL | Modifiers::ALT,
                            Code::KeyR,
                            "Ctrl+Alt+R",
                        ),
                        (
                            Modifiers::CONTROL | Modifiers::ALT,
                            Code::KeyS,
                            "Ctrl+Alt+S",
                        ),
                    ],
                    &mut errors,
                );
                let (suppress, suppress_label) = register_first(
                    &manager,
                    &[
                        (
                            Modifiers::CONTROL | Modifiers::ALT,
                            Code::KeyX,
                            "Ctrl+Alt+X",
                        ),
                        (
                            Modifiers::CONTROL | Modifiers::SHIFT,
                            Code::KeyX,
                            "Ctrl+Shift+X",
                        ),
                        (
                            Modifiers::CONTROL | Modifiers::ALT,
                            Code::F11,
                            "Ctrl+Alt+F11",
                        ),
                    ],
                    &mut errors,
                );
                let error = if errors.is_empty() {
                    None
                } else {
                    Some("部分快捷键被系统占用，已自动切换备用键。".to_owned())
                };
                Self {
                    manager: Some(manager),
                    down,
                    safe,
                    suppress,
                    down_label,
                    safe_label,
                    suppress_label,
                    error,
                }
            }
            Err(error) => Self {
                manager: None,
                down: 0,
                safe: 0,
                suppress: 0,
                down_label: "未绑定".to_owned(),
                safe_label: "未绑定".to_owned(),
                suppress_label: "未绑定".to_owned(),
                error: Some(format!("全局快捷键不可用：{}", error)),
            },
        }
    }
}


#[derive(Clone)]
struct CompanionApi {
    base: String,
    token: String,
    agent: ureq::Agent,
}

impl CompanionApi {
    fn new(base: String, token: String) -> Self {
        let mut builder = ureq::AgentBuilder::new().timeout(Duration::from_secs(8));
        if let Ok(tls) = ureq::native_tls::TlsConnector::new() {
            builder = builder.tls_connector(Arc::new(tls));
        }
        Self {
            base: base.trim_end_matches('/').to_owned(),
            token,
            agent: builder.build(),
        }
    }

    fn auth(&self) -> Result<serde_json::Value, String> {
        let url = format!("{}/api/companion/auth", self.base);
        self.send(self.agent.post(&url), Some(serde_json::json!({ "token": self.token })))
    }

    fn sync_identity(&self, game_geid: &str) -> Result<serde_json::Value, String> {
        let url = format!("{}/api/companion/identity", self.base);
        self.send(self.agent.post(&url), Some(serde_json::json!({ "playerGeid": game_geid })))
    }

    fn dashboard(&self) -> Result<serde_json::Value, String> {
        let url = format!("{}/api/dashboard", self.base);
        self.send(self.agent.get(&url), None)
    }

    fn ticker(&self) -> Result<serde_json::Value, String> {
        let url = format!("{}/api/companion/ticker", self.base);
        self.send(self.agent.get(&url), None)
    }

    fn uec_index(&self) -> Result<serde_json::Value, String> {
        let url = format!("{}/api/companion/uec-index", self.base);
        self.send(self.agent.get(&url), None)
    }

    fn fetch_avatar(&self, path: &str) -> Result<Vec<u8>, String> {
        let path = path.trim();
        if path.is_empty() { return Err("空头像地址".to_owned()); }
        let url = if path.starts_with("http://") || path.starts_with("https://") {
            path.to_owned()
        } else {
            format!("{}{}", self.base, if path.starts_with('/') { path.to_owned() } else { format!("/{path}") })
        };
        let response = self.agent.get(&url).set("Accept", "image/png,image/jpeg,image/webp,image/gif,image/*").call()
            .map_err(|error| format!("头像请求失败：{error}"))?;
        let mut bytes = Vec::new();
        response.into_reader().take(6 * 1024 * 1024).read_to_end(&mut bytes)
            .map_err(|error| format!("头像读取失败：{error}"))?;
        if bytes.is_empty() { return Err("头像为空".to_owned()); }
        Ok(bytes)
    }

    fn market(&self) -> Result<serde_json::Value, String> {
        let url = format!("{}/api/market", self.base);
        self.send(self.agent.get(&url), None)
    }

    fn notifications(&self) -> Result<serde_json::Value, String> {
        let url = format!("{}/api/notifications", self.base);
        self.send(self.agent.get(&url), None)
    }

    fn set_duty(&self, availability: &str) -> Result<serde_json::Value, String> {
        let url = format!("{}/api/me/availability", self.base);
        self.send(self.agent.patch(&url), Some(serde_json::json!({ "availability": availability })))
    }

    fn create_beacon(&self, body: serde_json::Value) -> Result<serde_json::Value, String> {
        let url = format!("{}/api/beacons", self.base);
        self.send(self.agent.post(&url), Some(body))
    }

    fn accept_beacon(&self, id: &str) -> Result<serde_json::Value, String> {
        let url = format!("{}/api/beacons/{}/accept", self.base, id);
        self.send(self.agent.post(&url), Some(serde_json::json!({})))
    }

    fn stream_events(&self, stop: Arc<AtomicBool>, tx: Sender<SseSignal>) {
        let url = format!("{}/api/stream", self.base);
        loop {
            if stop.load(Ordering::Relaxed) { return; }
            let mut builder = ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(8));
            if let Ok(tls) = ureq::native_tls::TlsConnector::new() {
                builder = builder.tls_connector(Arc::new(tls));
            }
            let agent = builder.build();
            let mut request = agent
                .get(&url)
                .set("Accept", "text/event-stream")
                .set("Cache-Control", "no-cache");
            if !self.token.is_empty() {
                request = request.set("Authorization", &format!("Bearer {}", self.token));
            }
            match request.call() {
                Ok(response) => {
                    let _ = tx.send(SseSignal::Connected);
                    let mut reader = BufReader::new(response.into_reader());
                    let mut line = String::new();
                    loop {
                        if stop.load(Ordering::Relaxed) { return; }
                        line.clear();
                        match reader.read_line(&mut line) {
                            Ok(0) => break,
                            Ok(_) => {
                                if let Some(data) = line.strip_prefix("data:") {
                                    let data = data.trim();
                                    if !data.is_empty() && data != "{\"type\":\"connected\"}" {
                                        let _ = tx.send(SseSignal::Data);
                                    }
                                }
                            }
                            Err(error) => {
                                let _ = tx.send(SseSignal::Error(format!("事件流读取失败：{error}")));
                                break;
                            }
                        }
                    }
                }
                Err(ureq::Error::Status(401, _)) => {
                    let _ = tx.send(SseSignal::Error("事件流 HTTP 401：令牌已失效".to_owned()));
                    return;
                }
                Err(error) => {
                    let _ = tx.send(SseSignal::Error(format!("事件流连接失败：{error}")));
                }
            }
            if stop.load(Ordering::Relaxed) { return; }
            std::thread::sleep(Duration::from_secs(4));
        }
    }

    fn complete_beacon(&self, id: &str, outcome: &str, note: &str) -> Result<serde_json::Value, String> {
        let url = format!("{}/api/beacons/{}/complete", self.base, id);
        self.send(self.agent.post(&url), Some(serde_json::json!({ "outcome": outcome, "completionNote": note })))
    }

    fn rate_beacon(&self, id: &str, score: i32, comment: &str, tags: &[String]) -> Result<serde_json::Value, String> {
        let url = format!("{}/api/beacons/{}/rate", self.base, id);
        self.send(self.agent.post(&url), Some(serde_json::json!({ "score": score, "comment": comment, "tags": tags })))
    }

    fn cancel_beacon(&self, id: &str, reason: &str, requester_deceased: bool) -> Result<serde_json::Value, String> {
        let url = format!("{}/api/beacons/{}/cancel", self.base, id);
        self.send(self.agent.post(&url), Some(serde_json::json!({ "reason": reason, "requesterDeceased": requester_deceased })))
    }

    fn handover_beacon(&self, id: &str, reason: &str) -> Result<serde_json::Value, String> {
        let url = format!("{}/api/beacons/{}/handover", self.base, id);
        self.send(self.agent.post(&url), Some(serde_json::json!({ "reason": reason })))
    }

    fn send(&self, request: ureq::Request, body: Option<serde_json::Value>) -> Result<serde_json::Value, String> {
        let request = if self.token.is_empty() {
            request
        } else {
            request.set("Authorization", &format!("Bearer {}", self.token))
        };
        let result = match body {
            Some(body) => request.set("Accept", "application/json").send_json(body),
            None => request.set("Accept", "application/json").call(),
        };
        match result {
            Ok(response) => response.into_json::<serde_json::Value>().map_err(|error| format!("响应解析失败：{error}")),
            Err(ureq::Error::Status(code, response)) => {
                let message = response
                    .into_json::<serde_json::Value>()
                    .ok()
                    .and_then(|value| value.get("error").and_then(|error| error.get("message")).and_then(|value| value.as_str()).map(str::to_owned))
                    .unwrap_or_else(|| format!("服务器返回 HTTP {code}"));
                Err(format!("HTTP {code}: {message}"))
            }
            Err(error) => Err(format!("网络不可达：{error}")),
        }
    }
}

enum SseSignal {
    Connected,
    Data,
    Error(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AlertKind {
    Signal,
    Warning,
    Critical,
    Success,
    Network,
}

impl AlertKind {
    fn all() -> [AlertKind; 5] {
        [AlertKind::Signal, AlertKind::Warning, AlertKind::Critical, AlertKind::Success, AlertKind::Network]
    }
    fn label(self) -> &'static str {
        match self {
            AlertKind::Signal => "信号接入 / SIGNAL",
            AlertKind::Warning => "异常警告 / WARNING",
            AlertKind::Critical => "危急覆盖 / CRITICAL",
            AlertKind::Success => "链路确认 / SUCCESS",
            AlertKind::Network => "网络事件 / NETWORK",
        }
    }
    fn code(self) -> &'static str {
        match self {
            AlertKind::Signal => "SIG-INT",
            AlertKind::Warning => "WRN-ALT",
            AlertKind::Critical => "CRT-OVR",
            AlertKind::Success => "OK-LNK",
            AlertKind::Network => "NET-EVT",
        }
    }
    fn tone(self) -> Color32 {
        match self {
            AlertKind::Signal => accent(),
            AlertKind::Warning => amber(),
            AlertKind::Critical => SIGNAL,
            AlertKind::Success => accent(),
            AlertKind::Network => cyan(),
        }
    }
}

struct AlertPopup {
    kind: AlertKind,
    title: String,
    body: String,
    started: Instant,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AuthPhase {
    Token,
    Checking,
    Failed,
    Granted,
}

struct AuthOutcome {
    user: serde_json::Value,
    dashboard: serde_json::Value,
    game_geid: Option<String>,
}

struct BeaconDraft {
    system: String,
    severity: String,
    location: String,
    title: String,
    description: String,
    threat: String,
    crew: i32,
}

impl Default for BeaconDraft {
    fn default() -> Self {
        Self {
            system: "斯坦顿".to_owned(),
            severity: "urgent".to_owned(),
            location: String::new(),
            title: String::new(),
            description: String::new(),
            threat: "未知".to_owned(),
            crew: 1,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum MissionRole {
    Requester,
    Responder,
}

#[derive(Clone)]
struct MissionTarget {
    id: String,
    code: String,
    title: String,
    counterpart: String,
    role: MissionRole,
}

#[derive(Clone, Copy)]
enum MissionAction {
    Complete,
    Cancel,
    Rate,
    Handover,
}

#[derive(Clone, Copy)]
enum PendingAction {
    Accept,
    Create,
    Complete,
    Rate,
    Cancel,
    Handover,
    Duty,
}

struct Notice {
    title_zh: String,
    title_en: String,
    title_ja: String,
    title_ko: String,
    body: String,
    color: Color32,
    started: Instant,
}

#[derive(Clone, Deserialize)]
struct UpdateInfo {
    version: String,
    #[serde(default)]
    notes: String,
    url: String,
    sha256: String,
    #[serde(default)]
    size: u64,
}

#[derive(Clone, PartialEq, Eq)]
enum UpdatePhase {
    Hidden,
    Checking,
    Available,
    Downloading { received: u64, total: u64 },
    Verifying,
    Applying,
    Error(String),
}

enum UpdateEvent {
    Available(UpdateInfo),
    UpToDate,
    CheckFailed,
    Progress(u64, u64),
    Verifying,
    Ready(PathBuf),
    Failed(String),
}

#[derive(Clone, Copy)]
struct FullscreenTransition {
    target: bool,
    sent: bool,
    started: Instant,
    restore_maximized: bool,
}

#[derive(Clone, Copy)]
struct ResizeDrag {
    start_pointer: egui::Pos2,
    start_outer_pos: egui::Pos2,
    start_size: egui::Vec2,
    left: bool,
    right: bool,
    top: bool,
    bottom: bool,
}

struct CompanionApp {
    config: Config,
    theme: ThemeKind,
    api: CompanionApi,
    auth_phase: AuthPhase,
    token_input: String,
    auth_rx: Option<Receiver<Result<AuthOutcome, String>>>,
    auth_error: Option<String>,
    browser_hint: Option<Instant>,
    auth_started: Option<Instant>,
    failed_at: Option<Instant>,
    entrance_started: Option<Instant>,
    linked: bool,
    dashboard: Option<serde_json::Value>,
    market: Option<serde_json::Value>,
    notifications: Option<serde_json::Value>,
    social_rx: Option<Receiver<Result<(serde_json::Value, serde_json::Value), String>>>,
    social_started: Instant,
    social_inflight: bool,
    last_pulse: Option<(Instant, Color32)>,
    poll_rx: Option<Receiver<Result<serde_json::Value, String>>>,
    poll_started: Instant,
    ticker: Option<serde_json::Value>,
    ticker_rx: Option<Receiver<Result<serde_json::Value, String>>>,
    ticker_inflight: bool,
    ticker_started: Instant,
    ticker_offset: f32,
    ticker_signature: String,
    ticker_last_frame: Instant,
    uec_index: Option<serde_json::Value>,
    uec_rx: Option<Receiver<Result<serde_json::Value, String>>>,
    uec_inflight: bool,
    uec_last_poll: Instant,
    poll_inflight: bool,
    sse_rx: Option<Receiver<SseSignal>>,
    sse_stop: Option<Arc<AtomicBool>>,
    sse_connected: bool,
    sse_error: Option<String>,
    sse_debounce: Option<Instant>,
    known_open: HashSet<String>,
    known_my: HashMap<String, String>,
    known_lottery: Option<String>,
    notices: Vec<Notice>,
    show_request: bool,
    draft: BeaconDraft,
    action_rx: Option<Receiver<Result<String, String>>>,
    action_busy: bool,
    action_error: Option<String>,
    pending_action: Option<PendingAction>,
    complete_target: Option<MissionTarget>,
    completion_outcome: String,
    completion_note: String,
    rate_target: Option<MissionTarget>,
    rating_score: i32,
    rating_comment: String,
    rating_tags: Vec<String>,
    cancel_target: Option<MissionTarget>,
    cancel_reason: String,
    handover_target: Option<MissionTarget>,
    handover_reason: String,
    phase: Phase,
    player: Option<String>,
    player_geid: Option<String>,
    log_status: String,
    watcher: Option<Watcher>,
    path_edit: String,
    events: Vec<UiEvent>,
    hotkeys: HotkeyState,
    brand_texture: Option<TextureHandle>,
    cinematic_warm: Option<TextureHandle>,
    cinematic_cold: Option<TextureHandle>,
    cinematic_violet: Option<TextureHandle>,
    cinematic_core: Option<TextureHandle>,
    alert_backdrop: Option<TextureHandle>,
    avatar_texture: Option<TextureHandle>,
    avatar_url: Option<String>,
    avatar_failed_url: Option<String>,
    avatar_loading: bool,
    avatar_rx: Option<Receiver<(String, Result<egui::ColorImage, String>)>>,
    tray_icon: Option<tray_icon::TrayIcon>,
    started: DateTime<Local>,
    downed_hint: bool,
    request_focus_location: bool,
    font_scale: f32,
    maximized: bool,
    fullscreen: bool,
    fullscreen_transition: Option<FullscreenTransition>,
    fullscreen_restore_maximized: bool,
    show_themes: bool,
    show_settings: bool,
    settings_tab: u8,
    alert: Option<AlertPopup>,
    sound_enabled: bool,
    brief_target: Option<serde_json::Value>,
    show_log: bool,
    log_page: usize,
    geometry_saved_at: Instant,
    geometry_last: Option<(Vec2, Pos2, bool)>,
    resize_drag: Option<ResizeDrag>,
    update_phase: UpdatePhase,
    update_info: Option<UpdateInfo>,
    update_rx: Option<Receiver<UpdateEvent>>,
    update_check_started: bool,
    update_last_check: Instant,
    update_ready_at: Option<Instant>,
    update_ready_path: Option<PathBuf>,
    post_update_until: Option<Instant>,
}

impl CompanionApp {
    fn new(cc: &eframe::CreationContext<'_>, post_update: bool) -> Self {
        #[cfg(target_os = "windows")]
        disable_dwm_transitions(cc);
        let config = load_config();
        set_active_palette(config.theme);
        set_global_font_scale(config.font_scale);
        set_global_density(config.density);
        apply_custom_colors_from_config(&config);
        install_fonts(&cc.egui_ctx);
        install_style(&cc.egui_ctx);
        cc.egui_ctx.options_mut(|options| options.zoom_with_keyboard = false);
        cc.egui_ctx.set_zoom_factor(1.0);
        let initial_font_scale = config.font_scale;
        let initial_token = config.companion_token.clone();
        let initial_theme = config.theme;
        let initial_sound = config.sound_enabled;
        let initial_maximized = config.window_maximized;
        let initial_fullscreen = config.window_fullscreen;
        let initial_server = config.server_url.clone();
        let initial_companion_token = config.companion_token.clone();
        let has_saved_token = !initial_token.trim().is_empty();
        let brand_texture = load_brand_texture(&cc.egui_ctx);
        let cinematic_warm = load_cinematic_texture(&cc.egui_ctx, include_bytes!("../assets/cinematic/bg_observation_warm.jpg"), "cz-cinematic-warm");
        let cinematic_cold = load_cinematic_texture(&cc.egui_ctx, include_bytes!("../assets/cinematic/bg_observation_cold.jpg"), "cz-cinematic-cold");
        let cinematic_violet = load_cinematic_texture(&cc.egui_ctx, include_bytes!("../assets/cinematic/bg_observation_violet.jpg"), "cz-cinematic-violet");
        let cinematic_core = load_cinematic_texture(&cc.egui_ctx, include_bytes!("../assets/cinematic/core_gyro.png"), "cz-cinematic-core");
        set_cinematic_panel_texture(load_cinematic_texture(&cc.egui_ctx, include_bytes!("../assets/cinematic/panel_glass.png"), "cz-cinematic-panel"));
        let alert_backdrop = load_cinematic_texture(&cc.egui_ctx, include_bytes!("../assets/cinematic/alert_breach.jpg"), "cz-alert-backdrop");
        let tray_icon = load_tray_icon();
        let path_edit = config.log_path.clone();
        let watcher = Some(Watcher::spawn(config.log_path.clone()));
        let hotkeys = HotkeyState::new();
        let hotkey_summary = format!(
            "快捷键：{} / {} / {}",
            hotkeys.down_label, hotkeys.safe_label, hotkeys.suppress_label
        );
        let mut app = Self {
            config,
            phase: Phase::Standby,
            player: None,
            player_geid: None,
            log_status: "等待游戏日志".to_owned(),
            watcher,
            path_edit,
            events: Vec::new(),
            hotkeys,
            brand_texture,
            cinematic_warm,
            cinematic_cold,
            cinematic_violet,
            cinematic_core,
            alert_backdrop,
            avatar_texture: None,
            avatar_url: None,
            avatar_failed_url: None,
            avatar_loading: false,
            avatar_rx: None,
            tray_icon,
            started: Local::now(),
            downed_hint: false,
            request_focus_location: false,
            font_scale: initial_font_scale,
            maximized: initial_maximized && !initial_fullscreen,
            fullscreen: initial_fullscreen,
            fullscreen_transition: None,
            fullscreen_restore_maximized: initial_fullscreen && initial_maximized,
            show_themes: false,
            show_settings: false,
            settings_tab: 0,
            alert: None,
            sound_enabled: initial_sound,
            brief_target: None,
            show_log: false,
            log_page: 0,
            geometry_saved_at: Instant::now(),
            geometry_last: None,
            resize_drag: None,
            update_phase: UpdatePhase::Hidden,
            update_info: None,
            update_rx: None,
            update_check_started: false,
            update_last_check: Instant::now() - Duration::from_secs(3600),
            update_ready_at: None,
            update_ready_path: None,
            post_update_until: if post_update { Some(Instant::now() + Duration::from_millis(2400)) } else { None },
            theme: initial_theme,
            api: CompanionApi::new(initial_server, initial_companion_token),
            auth_phase: if initial_token.trim().is_empty() { AuthPhase::Token } else { AuthPhase::Checking },
            token_input: initial_token,
            auth_rx: None,
            auth_error: None,
            browser_hint: None,
            auth_started: None,
            failed_at: None,
            entrance_started: None,
            linked: false,
            dashboard: None,
            market: None,
            notifications: None,
            social_rx: None,
            social_started: Instant::now() - Duration::from_secs(60),
            social_inflight: false,
            last_pulse: None,
            poll_rx: None,
            poll_started: Instant::now(),
            ticker: None,
            ticker_rx: None,
            ticker_inflight: false,
            ticker_started: Instant::now() - Duration::from_secs(30),
            ticker_offset: 0.0,
            ticker_signature: String::new(),
            ticker_last_frame: Instant::now(),
            uec_index: None,
            uec_rx: None,
            uec_inflight: false,
            uec_last_poll: Instant::now() - Duration::from_secs(3600),
            poll_inflight: false,
            sse_rx: None,
            sse_stop: None,
            sse_connected: false,
            sse_error: None,
            sse_debounce: None,
            known_open: HashSet::new(),
            known_my: HashMap::new(),
            known_lottery: None,
            notices: Vec::new(),
            show_request: false,
            draft: BeaconDraft::default(),
            action_rx: None,
            action_busy: false,
            action_error: None,
            pending_action: None,
            complete_target: None,
            completion_outcome: "stabilized".to_owned(),
            completion_note: String::new(),
            rate_target: None,
            rating_score: 5,
            rating_comment: String::new(),
            rating_tags: Vec::new(),
            cancel_target: None,
            cancel_reason: String::new(),
            handover_target: None,
            handover_reason: String::new(),
        };
        if !has_saved_token {
            app.push_event(EventLevel::Info, "终端就绪 / 等待 令牌");
        } else {
            app.push_event(EventLevel::Info, "本机令牌已加载 / 自动接入");
            app.begin_auth();
        }
        app.push_event(EventLevel::Info, "终端就绪 / 本地终端已启动");
        app.push_event(EventLevel::Info, hotkey_summary);
        app
    }

    fn push_event(&mut self, level: EventLevel, text: impl Into<String>) {
        self.events.push(UiEvent {
            at: Local::now(),
            level,
            text: text.into(),
        });
        if self.events.len() > 80 {
            self.events.remove(0);
        }
    }

    fn set_path(&mut self, path: String) {
        self.config.log_path = path.clone();
        self.path_edit = path;
        save_config(&self.config);
        self.watcher = Some(Watcher::spawn(self.config.log_path.clone()));
        self.log_status = "正在重连 / 游戏日志".to_owned();
        self.push_event(EventLevel::Info, "日志源已切换，等待链路确认");
    }

    fn reconnect(&mut self) {
        self.watcher = Some(Watcher::spawn(self.config.log_path.clone()));
        self.log_status = "正在重连 / 游戏日志".to_owned();
        self.push_event(EventLevel::Info, "正在重新连接日志源");
    }

    fn poll_log(&mut self, ctx: &egui::Context) {
        let messages = {
            let Some(watcher) = &self.watcher else { return };
            let mut messages = Vec::new();
            while let Some(message) = watcher.try_recv() {
                messages.push(message);
            }
            messages
        };
        for message in messages {
            match message.kind {
                LogKind::Player => {
                    let mut parts = message.text.splitn(2, '|');
                    let handle = parts.next().unwrap_or("unknown").to_owned();
                    let geid = parts.next().unwrap_or("").to_owned();
                    let handle_changed = self.player.as_deref() != Some(handle.as_str());
                    let geid_changed = self.player_geid.as_deref() != Some(geid.as_str());
                    if handle_changed || geid_changed {
                        self.player = Some(handle.clone());
                        self.player_geid = Some(geid.clone());
                        if handle_changed {
                            self.push_event(
                                EventLevel::Good,
                                format!("RSI 链路 / 已识别本机玩家 {}", handle),
                            );
                        }
                        if !geid.is_empty() && !self.api.token.is_empty() {
                            let api = self.api.clone();
                            let sync_geid = geid.clone();
                            std::thread::spawn(move || {
                                let _ = api.sync_identity(&sync_geid);
                            });
                        }
                    }
                }
                LogKind::Status => {
                    let mut parts = message.text.splitn(3, '|');
                    let state = parts.next().unwrap_or("unknown");
                    if state == "online" {
                        let length = parts.next().unwrap_or("0");
                        self.log_status = format!("在线 / {} 字节", length);
                    } else {
                        self.log_status = "未找到游戏日志".to_owned();
                    }
                }
                LogKind::Spawn => {
                    if self.phase == Phase::Standby
                        || self.phase == Phase::Suppressed
                        || self.phase == Phase::Dead
                    {
                        self.phase = Phase::Linked;
                    }
                    self.push_event(EventLevel::Good, "日志 / 已同步进入游戏");
                }
                LogKind::Downed => {
                    self.downed_hint = true;
                    self.push_event(
                        EventLevel::Signal,
                        format!("日志 / 检测到倒地提示：{}", message.text),
                    );
                }
                LogKind::Dead => {
                    self.phase = Phase::Dead;
                    self.downed_hint = false;
                    if let Some((_, code, status)) = self.own_active_beacon() {
                        let status_copy = status.clone();
                        self.close_own_beacon_async(&status_copy, true, "requester_deceased", &code);
                    }
                    let _ = ctx;
                    self.push_event(
                        EventLevel::Warn,
                        format!("日志 / 检测到死亡状态：{}", message.text),
                    );
                }
                LogKind::Medbed => {
                    self.push_event(
                        EventLevel::Info,
                        "日志 / 医疗床相关提示（可能是教学，不代表真实治疗）",
                    );
                }
                LogKind::ShipDestroyed => {
                    self.push_event(EventLevel::Warn, "日志 / 载具销毁事件已记录");
                }
                LogKind::Notice => {
                    self.push_event(EventLevel::Info, format!("日志 / {}", message.text));
                }
            }
        }
    }

    fn poll_hotkeys(&mut self, ctx: &egui::Context) {
        while let Ok(event) = GlobalHotKeyEvent::receiver().try_recv() {
            if event.state != HotKeyState::Pressed {
                continue;
            }
            if event.id == self.hotkeys.down {
                self.action_down(ctx);
            } else if event.id == self.hotkeys.safe {
                self.action_safe(ctx);
            } else if event.id == self.hotkeys.suppress {
                self.action_suppress(ctx);
            }
        }
    }

    fn focus_companion(&self, ctx: &egui::Context) {
        ctx.send_viewport_cmd(ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(ViewportCommand::Focus);
    }

    fn own_active_beacon(&self) -> Option<(String, String, String)> {
        let dashboard = self.dashboard.as_ref()?;
        let my_id = dashboard.get("user").and_then(|value| value.get("id")).and_then(|value| value.as_str())?;
        let beacons = dashboard.get("myBeacons").and_then(|value| value.as_array())?;
        beacons.iter().find_map(|beacon| {
            let requester_id = beacon.get("requester").and_then(|value| value.get("id")).and_then(|value| value.as_str()).unwrap_or("");
            let status = beacon.get("status").and_then(|value| value.as_str()).unwrap_or("");
            if requester_id != my_id || (status != "open" && status != "accepted") {
                return None;
            }
            let id = beacon.get("id").and_then(|value| value.as_str())?.to_owned();
            let code = beacon.get("code").and_then(|value| value.as_str()).unwrap_or("SIGNAL").to_owned();
            Some((id, code, status.to_owned()))
        })
    }

    fn open_sos_composer(&mut self, ctx: &egui::Context) {
        if !self.linked || self.api.token.is_empty() {
            self.push_event(
                EventLevel::Warn,
                "网络 / 尚未接入信标网络，请先在首屏完成令牌接入",
            );
            self.focus_companion(ctx);
            return;
        }
        if let Some((_, code, status)) = self.own_active_beacon() {
            self.focus_companion(ctx);
            self.push_event(
                EventLevel::Warn,
                format!("网络 / 已有求援 {code}（{status}），请先处理当前信标"),
            );
            return;
        }
        self.draft.severity = "critical".to_owned();
        if self.draft.title.trim().is_empty() {
            self.draft.title = "紧急医疗求援".to_owned();
        }
        if self.draft.description.trim().is_empty() {
            self.draft.description = "本机玩家已倒地，请求最近的医疗救援。".to_owned();
        }
        self.draft.crew = self.draft.crew.max(1);
        self.action_error = None;
        self.show_request = true;
        self.request_focus_location = true;
        self.focus_companion(ctx);
        self.push_event(
            EventLevel::Signal,
            "快捷键 / 紧急求援发布台已打开，请确认位置后发送",
        );
    }

    fn close_own_beacon_async(&mut self, status: &str, requester_deceased: bool, reason: &str, code: &str) {
        if status != "open" && status != "accepted" {
            return;
        }
        if status == "accepted" && !requester_deceased {
            self.push_event(
                EventLevel::Warn,
                "网络 / 求援已被接受，需联系调度台终止；本机未自动关闭",
            );
            return;
        }
        if self.action_busy {
            return;
        }
        let Some((id, code, _)) = self.own_active_beacon() else { return };
        if id.is_empty() {
            return;
        }
        self.action_busy = true;
        self.action_error = None;
        self.pending_action = Some(PendingAction::Cancel);
        let api = self.api.clone();
        let reason = reason.to_owned();
        let (tx, rx) = channel();
        self.action_rx = Some(rx);
        self.push_event(
            EventLevel::Info,
            format!("网络 / 正在关闭求援 {code}"),
        );
        std::thread::spawn(move || {
            let result = api.cancel_beacon(&id, &reason, requester_deceased).map(|value| {
                value.get("message").and_then(|value| value.as_str()).unwrap_or("信标已关闭。").to_owned()
            });
            let _ = tx.send(result);
        });
    }

    fn action_down(&mut self, ctx: &egui::Context) {
        self.phase = Phase::Downed;
        self.downed_hint = true;
        self.open_sos_composer(ctx);
    }

    fn action_safe(&mut self, ctx: &egui::Context) {
        self.phase = Phase::Safe;
        self.downed_hint = false;
        self.push_event(EventLevel::Good, "快捷键 / 已恢复，清空倒地提示");
        if let Some((_, code, status)) = self.own_active_beacon() {
            let status_copy = status.clone();
            self.close_own_beacon_async(&status_copy, false, "requester_recovered", &code);
        }
        self.focus_companion(ctx);
    }

    fn action_suppress(&mut self, ctx: &egui::Context) {
        self.phase = Phase::Suppressed;
        self.downed_hint = false;
        self.push_event(EventLevel::Warn, "快捷键 / 主动重生，正在中止本机求援");
        if let Some((_, code, status)) = self.own_active_beacon() {
            let status_copy = status.clone();
            self.close_own_beacon_async(&status_copy, true, "requester_deceased", &code);
        }
        self.focus_companion(ctx);
    }

    fn font_percent(&self) -> i32 {
        (self.font_scale * 100.0).round() as i32
    }

    fn adjust_font_scale(&mut self, delta: f32, ctx: &egui::Context) {
        self.font_scale = clamp_font_scale(self.font_scale + delta);
        self.config.font_scale = self.font_scale;
        set_global_font_scale(self.font_scale);
        save_config(&self.config);
        install_style(ctx);
    }

    fn rail_width(&self, ctx: &egui::Context, base: f32) -> f32 {
        let base = if is_minimal() { base - 8.0 } else { base };
        let width = ctx.screen_rect().width();
        if width < 900.0 {
            base * 0.78
        } else if width < 1040.0 {
            base * 0.88
        } else {
            base
        }
    }

    fn begin_auth(&mut self) {
        self.stop_sse();
        let token = self.token_input.trim().to_owned();
        if token.is_empty() {
            self.auth_phase = AuthPhase::Failed;
            self.auth_error = Some("请输入网站个人档案中生成的 令牌。".to_owned());
            self.failed_at = Some(Instant::now());
            return;
        }
        self.config.companion_token = token.clone();
        save_config(&self.config);
        if let Err(error) = save_token_file(&token) {
            self.push_event(EventLevel::Warn, format!("本机令牌写入失败：{error}"));
        }
        self.auth_phase = AuthPhase::Checking;
        self.auth_error = None;
        self.action_error = None;
        self.auth_started = Some(Instant::now());
        let api = CompanionApi::new(self.config.server_url.clone(), token.clone());
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let result = api.auth().and_then(|value| {
                let user = value.get("user").cloned().ok_or_else(|| "认证响应缺少用户信息。".to_owned())?;
                let dashboard = value.get("dashboard").cloned().ok_or_else(|| "认证响应缺少网络状态。".to_owned())?;
                let game_geid = user.get("gameGeid").and_then(|value| value.as_str()).map(str::trim).filter(|value| !value.is_empty()).map(str::to_owned);
                Ok(AuthOutcome { user, dashboard, game_geid })
            });
            let _ = tx.send(result);
        });
        self.auth_rx = Some(rx);
    }

    fn poll_auth(&mut self) {
        let Some(rx) = &self.auth_rx else { return };
        let received = rx.try_recv();
        match received {
            Ok(Ok(outcome)) => {
                self.auth_rx = None;
                self.config.companion_token = self.token_input.trim().to_owned();
                self.api = CompanionApi::new(self.config.server_url.clone(), self.config.companion_token.clone());
                save_config(&self.config);
                self.auth_phase = AuthPhase::Granted;
                self.auth_error = None;
                if self.sound_enabled { play_sound(SoundCue::Good); }
                if self.player_geid.is_none() {
                    self.player_geid = outcome.game_geid.clone();
                }
                self.entrance_started = Some(Instant::now());
                self.dashboard = Some(outcome.dashboard.clone());
                self.apply_dashboard(outcome.dashboard, false);
                let _ = outcome.user;
                self.poll_started = Instant::now();
                self.poll_inflight = false;
                self.start_sse();
                self.spawn_poll();
            }
            Ok(Err(error)) => {
                self.auth_rx = None;
                self.auth_phase = AuthPhase::Failed;
                self.auth_error = Some(error);
                if self.sound_enabled { play_sound(SoundCue::Warn); }
                self.failed_at = Some(Instant::now());
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.auth_rx = None;
                self.auth_phase = AuthPhase::Failed;
                self.auth_error = Some("认证线程已断开。".to_owned());
                self.failed_at = Some(Instant::now());
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
        }
    }

    fn start_sse(&mut self) {
        self.stop_sse();
        let (tx, rx) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        self.sse_stop = Some(stop.clone());
        self.sse_rx = Some(rx);
        self.sse_connected = false;
        self.sse_error = None;
        self.sse_debounce = None;
        let api = self.api.clone();
        std::thread::spawn(move || api.stream_events(stop, tx));
    }

    fn stop_sse(&mut self) {
        if let Some(stop) = self.sse_stop.take() {
            stop.store(true, Ordering::Relaxed);
        }
        self.sse_rx = None;
        self.sse_connected = false;
        self.sse_debounce = None;
    }

    fn poll_sse(&mut self) {
        let mut connected_now = false;
        let mut error = None;
        let mut got_data = false;
        if let Some(rx) = &self.sse_rx {
            while let Ok(signal) = rx.try_recv() {
                match signal {
                    SseSignal::Connected => connected_now = true,
                    SseSignal::Data => got_data = true,
                    SseSignal::Error(message) => error = Some(message),
                }
            }
        }
        if connected_now && !self.sse_connected {
            self.sse_connected = true;
            self.sse_error = None;
            self.push_event(EventLevel::Info, "实时 / 事件流已连接");
        }
        if let Some(message) = error {
            if self.sse_connected {
                self.push_event(EventLevel::Warn, format!("实时 / {message}"));
            }
            self.sse_connected = false;
            self.sse_error = Some(message);
        }
        if got_data {
            self.sse_debounce = Some(Instant::now());
        }
        if let Some(started) = self.sse_debounce {
            if started.elapsed() >= Duration::from_millis(250) {
                self.sse_debounce = None;
                self.poll_started = Instant::now() - Duration::from_secs(3);
            }
        }
    }

    fn poll_social(&mut self) {
        let Some(rx) = &self.social_rx else { return };
        match rx.try_recv() {
            Ok(Ok((market, notifications))) => {
                self.market = Some(market);
                self.notifications = Some(notifications);
                self.social_rx = None;
                self.social_inflight = false;
                self.social_started = Instant::now();
            }
            Ok(Err(_)) => {
                self.social_rx = None;
                self.social_inflight = false;
                self.social_started = Instant::now();
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.social_rx = None;
                self.social_inflight = false;
                self.social_started = Instant::now();
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
        }
    }

    fn spawn_social_poll(&mut self) {
        if !self.linked || self.social_inflight || self.social_rx.is_some() { return; }
        if self.social_started.elapsed() < Duration::from_secs(35) { return; }
        self.social_inflight = true;
        self.social_started = Instant::now();
        let api = self.api.clone();
        let (tx, rx) = channel();
        self.social_rx = Some(rx);
        std::thread::spawn(move || {
            let market = api.market();
            let notifications = api.notifications();
            match (market, notifications) {
                (Ok(market), Ok(notifications)) => { let _ = tx.send(Ok((market, notifications))); }
                (Ok(market), Err(_)) => { let _ = tx.send(Ok((market, serde_json::json!({ "notifications": [], "unreadCount": 0 })))); }
                (Err(error), _) => { let _ = tx.send(Err(error)); }
            }
        });
    }

    fn toggle_duty(&mut self) {
        if self.action_busy { return; }
        let availability = self.dashboard.as_ref()
            .and_then(|value| value.get("user"))
            .and_then(|value| value.get("availability"))
            .and_then(|value| value.as_str())
            .unwrap_or("off_duty");
        let target = if availability == "on_call" { "off_duty" } else { "on_call" };
        self.last_pulse = Some((Instant::now(), if target == "on_call" { accent() } else { amber() }));
        self.action_busy = true;
        self.action_error = None;
        self.pending_action = Some(PendingAction::Duty);
        let api = self.api.clone();
        let (tx, rx) = channel();
        self.action_rx = Some(rx);
        std::thread::spawn(move || {
            let result = api.set_duty(target).map(|value| {
                value.get("message").and_then(|value| value.as_str()).unwrap_or(if target == "on_call" { "已进入值班序列。" } else { "已结束本轮值班。" }).to_owned()
            });
            let _ = tx.send(result);
        });
    }

    fn spawn_poll(&mut self) {
        if self.auth_phase != AuthPhase::Granted || self.poll_inflight {
            return;
        }
        let interval = if self.sse_connected { Duration::from_secs(15) } else { Duration::from_secs(3) };
        if self.poll_started.elapsed() < interval {
            return;
        }
        let api = self.api.clone();
        let (tx, rx) = channel();
        self.poll_rx = Some(rx);
        self.poll_inflight = true;
        std::thread::spawn(move || {
            let _ = tx.send(api.dashboard());
        });
    }

    fn spawn_ticker_poll(&mut self) {
        if self.auth_phase != AuthPhase::Granted || self.ticker_inflight {
            return;
        }
        if self.ticker_started.elapsed() < Duration::from_secs(20) {
            return;
        }
        let api = self.api.clone();
        let (tx, rx) = channel();
        self.ticker_rx = Some(rx);
        self.ticker_inflight = true;
        std::thread::spawn(move || {
            let _ = tx.send(api.ticker());
        });
    }

    fn poll_ticker(&mut self) {
        let Some(rx) = &self.ticker_rx else { return };
        match rx.try_recv() {
            Ok(Ok(value)) => {
                self.ticker_rx = None;
                self.ticker_inflight = false;
                self.ticker_started = Instant::now();
                self.apply_ticker(value);
            }
            Ok(Err(_)) => {
                self.ticker_rx = None;
                self.ticker_inflight = false;
                self.ticker_started = Instant::now();
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.ticker_rx = None;
                self.ticker_inflight = false;
                self.ticker_started = Instant::now();
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
        }
    }

    fn spawn_uec_poll(&mut self) {
        if self.auth_phase != AuthPhase::Granted || self.uec_inflight {
            return;
        }
        if self.uec_last_poll.elapsed() < Duration::from_secs(30 * 60) {
            return;
        }
        let api = self.api.clone();
        let (tx, rx) = channel();
        self.uec_rx = Some(rx);
        self.uec_inflight = true;
        std::thread::spawn(move || {
            let _ = tx.send(api.uec_index());
        });
    }

    fn poll_uec(&mut self) {
        let Some(rx) = &self.uec_rx else { return };
        match rx.try_recv() {
            Ok(Ok(value)) => {
                self.uec_rx = None;
                self.uec_inflight = false;
                self.uec_last_poll = Instant::now();
                self.uec_index = Some(value);
            }
            Ok(Err(_)) | Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.uec_rx = None;
                self.uec_inflight = false;
                self.uec_last_poll = Instant::now();
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
        }
    }

    fn apply_ticker(&mut self, value: serde_json::Value) {
        let signature = serde_json::to_string(value.get("announcements").unwrap_or(&serde_json::Value::Null))
            .unwrap_or_default()
            + "|"
            + &serde_json::to_string(value.get("uex").unwrap_or(&serde_json::Value::Null)).unwrap_or_default();
        if signature != self.ticker_signature {
            self.ticker_signature = signature;
            self.ticker_offset = 0.0;
        }
        self.ticker = Some(value);
    }

    fn poll_dashboard(&mut self) {
        let Some(rx) = &self.poll_rx else { return };
        match rx.try_recv() {
            Ok(Ok(value)) => {
                self.poll_rx = None;
                self.poll_inflight = false;
                self.poll_started = Instant::now();
                self.apply_dashboard(value, true);
            }
            Ok(Err(error)) => {
                self.poll_rx = None;
                self.poll_inflight = false;
                self.poll_started = Instant::now();
                if error.contains("HTTP 401") || error.contains("AUTH") {
                    self.stop_sse();
                    self.linked = false;
                    self.auth_phase = AuthPhase::Token;
                    self.auth_error = Some("令牌已失效或被重置。请在网站个人档案生成新的令牌。".to_owned());
                    self.dashboard = None;
                    self.show_request = false;
                } else {
                    self.push_event(EventLevel::Warn, format!("网络 / {error}"));
                }
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.poll_rx = None;
                self.poll_inflight = false;
                self.poll_started = Instant::now();
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
        }
    }

    fn ensure_avatar(&mut self, ctx: &egui::Context) {
        let mut received = None;
        if let Some(rx) = &self.avatar_rx {
            match rx.try_recv() {
                Ok(value) => { received = Some(value); self.avatar_rx = None; }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => { self.avatar_rx = None; self.avatar_loading = false; }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        if let Some((url, result)) = received {
            self.avatar_loading = false;
            if self.avatar_url.as_deref() == Some(url.as_str()) {
                match result {
                    Ok(image) => self.avatar_texture = Some(ctx.load_texture("cz-operator-avatar", image, TextureOptions::LINEAR)),
                    Err(_) => self.avatar_failed_url = Some(url),
                }
            }
        }
        let url = self.dashboard.as_ref()
            .and_then(|value| value.get("user"))
            .and_then(|value| value.get("avatarUrl"))
            .and_then(|value| value.as_str())
            .unwrap_or("")
            .trim()
            .to_owned();
        if url.is_empty() {
            self.avatar_url = None;
            self.avatar_texture = None;
            self.avatar_loading = false;
            return;
        }
        if self.avatar_url.as_deref() == Some(url.as_str()) || self.avatar_failed_url.as_deref() == Some(url.as_str()) {
            return;
        }
        self.avatar_url = Some(url.clone());
        self.avatar_texture = None;
        self.avatar_failed_url = None;
        self.avatar_loading = true;
        let api = self.api.clone();
        let (tx, rx) = channel();
        self.avatar_rx = Some(rx);
        std::thread::spawn(move || {
            let result = api.fetch_avatar(&url).and_then(|bytes| {
                let image = image::load_from_memory(&bytes).map_err(|error| format!("头像解码失败：{error}"))?;
                let rgba = image.to_rgba8();
                let (width, height) = rgba.dimensions();
                Ok(egui::ColorImage::from_rgba_unmultiplied([width as usize, height as usize], rgba.as_raw()))
            });
            let _ = tx.send((url, result));
        });
    }

    fn apply_dashboard(&mut self, value: serde_json::Value, announce: bool) {
        let first_dashboard = self.dashboard.is_none();
        if let Some(lottery) = value.get("lottery").and_then(|value| value.as_object()) {
            let id = lottery.get("id").and_then(|value| value.as_str()).unwrap_or("").to_owned();
            if !id.is_empty() {
                let is_new = self.known_lottery.as_deref() != Some(id.as_str());
                if announce && !first_dashboard && is_new {
                    let prize = lottery.get("prizeName").and_then(|value| value.as_str()).unwrap_or("奖品");
                    let cost = lottery.get("entryCost").and_then(|value| value.as_u64()).unwrap_or(100);
                    self.add_notice(
                        "新的抽奖活动",
                        "NEW LOTTERY DRAW",
                        "新しい抽選イベント",
                        "새 추첨 이벤트",
                        format!("{} · {} CREDITS / 抽奖券", prize, cost),
                        danger(),
                    );
                }
                self.known_lottery = Some(id);
            }
        }
        let mut next_open = HashSet::new();
        if let Some(open) = value.get("openBeacons").and_then(|value| value.as_array()) {
            for beacon in open {
                if let Some(id) = beacon.get("id").and_then(|value| value.as_str()) {
                    next_open.insert(id.to_owned());
                    if announce && !self.known_open.contains(id) {
                        let code = beacon.get("code").and_then(|value| value.as_str()).unwrap_or("SIGNAL");
                        let system = beacon.get("system").and_then(|value| value.as_str()).unwrap_or("未知星域");
                        let title = beacon.get("title").and_then(|value| value.as_str()).unwrap_or("医疗请求");
                        let severity = beacon.get("severity").and_then(|value| value.as_str()).unwrap_or("urgent");
                        let color = if severity == "critical" { danger() } else if severity == "urgent" { amber() } else { accent() };
                        self.add_notice(
                            "新的医疗信标",
                            "NEW MEDICAL BEACON",
                            "新しい救難信号",
                            "새 구조 신호",
                            format!("{code} · {system} / {title}"),
                            color,
                        );
                        if self.sound_enabled { play_sound(SoundCue::Incoming); }
                    }
                }
            }
        }
        let mut next_my = HashMap::new();
        if let Some(mine) = value.get("myBeacons").and_then(|value| value.as_array()) {
            for beacon in mine {
                let Some(id) = beacon.get("id").and_then(|value| value.as_str()) else { continue };
                let status = beacon.get("status").and_then(|value| value.as_str()).unwrap_or("open");
                next_my.insert(id.to_owned(), status.to_owned());
                if announce && self.known_my.get(id).map(String::as_str) != Some(status) {
                    let code = beacon.get("code").and_then(|value| value.as_str()).unwrap_or("SIGNAL");
                    if status == "accepted" {
                        self.add_notice("救援员已接入", "RESCUER LINKED", "救助隊が接続", "구조대 연결됨", format!("{code} · 救援契约已生效。"), accent());
                        if self.sound_enabled { play_sound(SoundCue::Good); }
                    } else if status == "completed" {
                        self.add_notice("救援已完成", "RESCUE COMPLETE", "救助完了", "구조 완료", format!("{code} · 完成记录已归档。"), accent());
                        if self.sound_enabled { play_sound(SoundCue::Good); }
                    } else if status == "cancelled" {
                        self.add_notice("信标已关闭", "BEACON CLOSED", "ビーコン終了", "비컨 종료", format!("{code} · 当前请求已结束。"), MUTED);
                    }
                }
            }
        }
        self.known_open = next_open;
        self.known_my = next_my;
        self.dashboard = Some(value);
    }

    fn speak(&self, text: &str) {
        if self.config.voice_enabled && !text.trim().is_empty() {
            speak_text(text, self.config.voice_volume, self.config.voice_rate, &self.config.voice_name);
        }
    }

    fn add_notice(&mut self, zh: &str, en: &str, ja: &str, ko: &str, body: String, color: Color32) {
        self.notices.push(Notice {
            title_zh: zh.to_owned(),
            title_en: en.to_owned(),
            title_ja: ja.to_owned(),
            title_ko: ko.to_owned(),
            body: body.clone(),
            color,
            started: Instant::now(),
        });
        if self.notices.len() > 3 {
            self.notices.remove(0);
        }
        self.last_pulse = Some((Instant::now(), color));
        if self.config.alerts_enabled && self.alert.is_none() {
            let kind = if color == danger() || zh.contains("危急") {
                AlertKind::Critical
            } else if color == amber() {
                AlertKind::Warning
            } else if zh.contains("网络") {
                AlertKind::Network
            } else {
                AlertKind::Signal
            };
            self.alert = Some(AlertPopup { kind, title: zh.to_owned(), body: body.clone(), started: Instant::now() });
        }
        self.speak(&format!("{}。{}", zh, body));
    }

    fn accept_beacon(&mut self, id: String) {
        if self.action_busy {
            return;
        }
        self.action_busy = true;
        self.action_error = None;
        self.pending_action = Some(PendingAction::Accept);
        let api = self.api.clone();
        let (tx, rx) = channel();
        self.action_rx = Some(rx);
        std::thread::spawn(move || {
            let result = api.accept_beacon(&id).map(|value| {
                value.get("message").and_then(|value| value.as_str()).unwrap_or("救援契约已生效。").to_owned()
            });
            let _ = tx.send(result);
        });
    }

    fn submit_request(&mut self) {
        if self.action_busy {
            return;
        }
        let title = self.draft.title.trim();
        let description = self.draft.description.trim();
        let location = self.draft.location.trim();
        if title.chars().count() < 3 || description.chars().count() < 10 || location.chars().count() < 2 {
            self.action_error = Some("标题至少 3 字，现场描述至少 10 字，精确位置至少 2 字。".to_owned());
            return;
        }
        self.action_busy = true;
        self.action_error = None;
        self.pending_action = Some(PendingAction::Create);
        let api = self.api.clone();
        let body = serde_json::json!({
            "category": "医疗救援",
            "severity": self.draft.severity,
            "system": self.draft.system,
            "location": location,
            "title": title,
            "description": description,
            "ship": "",
            "threat": self.draft.threat,
            "crewSize": self.draft.crew
        });
        let (tx, rx) = channel();
        self.action_rx = Some(rx);
        std::thread::spawn(move || {
            let result = api.create_beacon(body).map(|value| {
                value.get("beacon").and_then(|beacon| beacon.get("code")).and_then(|value| value.as_str()).map(|code| format!("信标 {code} 已广播。")).unwrap_or_else(|| "信标已广播。".to_owned())
            });
            let _ = tx.send(result);
        });
    }

    fn complete_mission(&mut self, target: MissionTarget, outcome: String, note: String) {
        if self.action_busy { return; }
        self.action_busy = true;
        self.action_error = None;
        self.pending_action = Some(PendingAction::Complete);
        let api = self.api.clone();
        let (tx, rx) = channel();
        self.action_rx = Some(rx);
        std::thread::spawn(move || {
            let result = api.complete_beacon(&target.id, &outcome, &note).map(|value| {
                value.get("message").and_then(|value| value.as_str()).unwrap_or("救援已完成归档。").to_owned()
            });
            let _ = tx.send(result);
        });
    }

    fn rate_mission(&mut self, target: MissionTarget, score: i32, comment: String, tags: Vec<String>) {
        if self.action_busy { return; }
        self.action_busy = true;
        self.action_error = None;
        self.pending_action = Some(PendingAction::Rate);
        let api = self.api.clone();
        let (tx, rx) = channel();
        self.action_rx = Some(rx);
        std::thread::spawn(move || {
            let result = api.rate_beacon(&target.id, score, &comment, &tags).map(|value| {
                value.get("message").and_then(|value| value.as_str()).unwrap_or("评价已提交。").to_owned()
            });
            let _ = tx.send(result);
        });
    }

    fn cancel_mission(&mut self, target: MissionTarget, reason: String) {
        if self.action_busy { return; }
        self.action_busy = true;
        self.action_error = None;
        self.pending_action = Some(PendingAction::Cancel);
        let api = self.api.clone();
        let (tx, rx) = channel();
        self.action_rx = Some(rx);
        std::thread::spawn(move || {
            let result = api.cancel_beacon(&target.id, &reason, false).map(|value| {
                value.get("message").and_then(|value| value.as_str()).unwrap_or("信标已关闭。").to_owned()
            });
            let _ = tx.send(result);
        });
    }

    fn handover_mission(&mut self, target: MissionTarget, reason: String) {
        if self.action_busy { return; }
        self.action_busy = true;
        self.action_error = None;
        self.pending_action = Some(PendingAction::Handover);
        let api = self.api.clone();
        let (tx, rx) = channel();
        self.action_rx = Some(rx);
        std::thread::spawn(move || {
            let result = api.handover_beacon(&target.id, &reason).map(|value| {
                value.get("message").and_then(|value| value.as_str()).unwrap_or("交接申请已提交。").to_owned()
            });
            let _ = tx.send(result);
        });
    }

    fn poll_actions(&mut self) {
        let Some(rx) = &self.action_rx else { return };
        match rx.try_recv() {
            Ok(Ok(message)) => {
                self.action_rx = None;
                self.action_busy = false;
                self.action_error = None;
                let action = self.pending_action.take();
                if matches!(action, Some(PendingAction::Create)) {
                    self.show_request = false;
                }
                if matches!(action, Some(PendingAction::Complete)) {
                    self.complete_target = None;
                    self.completion_note.clear();
                }
                if matches!(action, Some(PendingAction::Rate)) {
                    self.rate_target = None;
                    self.rating_tags.clear();
                    self.rating_comment.clear();
                }
                if matches!(action, Some(PendingAction::Cancel)) {
                    self.cancel_target = None;
                    self.cancel_reason.clear();
                }
                if matches!(action, Some(PendingAction::Handover)) {
                    self.handover_target = None;
                    self.handover_reason.clear();
                }
                if matches!(action, Some(PendingAction::Duty)) {
                    self.social_started = Instant::now() - Duration::from_secs(40);
                }
                let (zh, en, ja, ko) = match action {
                    Some(PendingAction::Accept) => ("救援契约已建立", "RESCUE LINKED", "救助契約を締結", "구조 계약 체결"),
                    Some(PendingAction::Complete) => ("救援已完成", "RESCUE COMPLETE", "救助完了", "구조 완료"),
                    Some(PendingAction::Rate) => ("评价已提交", "RATING RECEIVED", "評価を送信", "평가 제출됨"),
                    Some(PendingAction::Cancel) => ("信标已关闭", "BEACON CLOSED", "ビーコン終了", "비컨 종료"),
                    Some(PendingAction::Handover) => ("交接申请已提交", "HANDOVER REQUESTED", "引き継ぎ申請", "인계 요청"),
                    Some(PendingAction::Duty) => ("值班状态已更新", "DUTY STATUS UPDATED", "当番状態を更新", "근무 상태 변경"),
                    _ => ("请求已接入网络", "REQUEST TRANSMITTED", "要請を送信", "요청 전송됨"),
                };
                self.push_event(EventLevel::Good, format!("操作 / {message}"));
                self.add_notice(zh, en, ja, ko, message, accent());
                if self.sound_enabled { play_sound(SoundCue::Good); }
                self.poll_started = Instant::now() - Duration::from_secs(3);
                self.spawn_poll();
            }
            Ok(Err(error)) => {
                self.action_rx = None;
                self.action_busy = false;
                self.action_error = Some(error);
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.action_rx = None;
                self.action_busy = false;
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
        }
    }

    fn toggle_autostart(&mut self) {
        let next = !self.config.auto_start;
        match apply_autostart(next) {
            Ok(()) => {
                self.config.auto_start = next;
                save_config(&self.config);
                self.push_event(EventLevel::Info, if next { "开机启动 / 已注册" } else { "开机启动 / 已取消" });
            }
            Err(error) => {
                self.push_event(EventLevel::Warn, format!("开机启动 / {error}"));
            }
        }
    }

    fn cinematic_background(&self) -> Option<&TextureHandle> {
        if !self.config.cinematic { return None; }
        match self.theme {
            ThemeKind::Violet | ThemeKind::Neon | ThemeKind::Phosphor => self.cinematic_violet.as_ref(),
            ThemeKind::Ice | ThemeKind::Minimal | ThemeKind::AcidGreen | ThemeKind::Blueprint | ThemeKind::Verdant => self.cinematic_cold.as_ref(),
            _ => self.cinematic_warm.as_ref(),
        }
    }

    fn toggle_sound(&mut self) {
        self.sound_enabled = !self.sound_enabled;
        self.config.sound_enabled = self.sound_enabled;
        save_config(&self.config);
        self.push_event(
            EventLevel::Info,
            if self.sound_enabled { "音频 / 本地提示音已开启" } else { "音频 / 本地提示音已静音" },
        );
        if self.sound_enabled {
            play_sound(SoundCue::Good);
        }
    }

    fn start_update_check(&mut self) {
        if self.update_check_started {
            return;
        }
        self.update_check_started = true;
        self.update_phase = UpdatePhase::Checking;
        let base = self.config.server_url.trim_end_matches('/').to_owned();
        let (tx, rx) = channel();
        self.update_rx = Some(rx);
        std::thread::spawn(move || {
            let agent = match ureq::AgentBuilder::new().timeout(Duration::from_secs(12)).build() {
                agent => agent,
            };
            let current = parse_version(env!("CARGO_PKG_VERSION")).unwrap_or((0, 0, 0));
            let result = (|| -> Result<Option<UpdateInfo>, String> {
                // Primary source: GitHub's latest release. A release may ship a
                // direct .exe asset with a GitHub-provided SHA-256 digest.
                let github_url = "https://api.github.com/repos/GuguguBear/CodeZeroCompanion/releases/latest";
                if let Ok(response) = agent.get(github_url).set("User-Agent", "CodeZeroCompanion-Updater").call() {
                    if let Ok(release) = response.into_json::<serde_json::Value>() {
                        let tag = release.get("tag_name").and_then(|value| value.as_str()).unwrap_or("");
                        if let Some(latest) = parse_version(tag) {
                            if latest > current {
                                let assets = release.get("assets").and_then(|value| value.as_array()).cloned().unwrap_or_default();
                                let asset = assets.iter().find(|asset| {
                                    asset.get("name").and_then(|value| value.as_str()).map(|name| name.to_ascii_lowercase().ends_with(".exe")).unwrap_or(false)
                                });
                                if let Some(asset) = asset {
                                    let url = asset.get("browser_download_url").and_then(|value| value.as_str()).unwrap_or("").to_owned();
                                    let digest = asset.get("digest").and_then(|value| value.as_str()).unwrap_or("").trim_start_matches("sha256:").to_owned();
                                    let size = asset.get("size").and_then(|value| value.as_u64()).unwrap_or(0);
                                    if !url.is_empty() && digest.len() >= 32 {
                                        return Ok(Some(UpdateInfo {
                                            version: tag.trim_start_matches('v').to_owned(),
                                            notes: release.get("body").and_then(|value| value.as_str()).unwrap_or("GitHub 自动更新").chars().take(500).collect(),
                                            url,
                                            sha256: digest,
                                            size,
                                        }));
                                    }
                                }
                            } else {
                                return Ok(None);
                            }
                        }
                    }
                }
                // Fallback: site manifest (also handles restricted GitHub access).
                let manifest_url = format!("{base}/companion-update.json");
                let response = agent.get(&manifest_url).call().map_err(|error| format!("无法连接更新服务器：{error}"))?;
                let info: UpdateInfo = response.into_json().map_err(|error| format!("更新清单格式无效：{error}"))?;
                let latest = parse_version(&info.version).ok_or_else(|| "更新清单版本号无效。".to_owned())?;
                if latest <= current {
                    return Ok(None);
                }
                if info.url.trim().is_empty() || info.sha256.trim().len() < 32 {
                    return Err("更新清单缺少下载地址或校验值。".to_owned());
                }
                Ok(Some(info))
            })();
            match result {
                Ok(Some(info)) => { let _ = tx.send(UpdateEvent::Available(info)); }
                Ok(None) => { let _ = tx.send(UpdateEvent::UpToDate); }
                Err(_) => { let _ = tx.send(UpdateEvent::CheckFailed); }
            }
        });
    }

    fn start_update_download(&mut self) {
        let Some(info) = self.update_info.clone() else { return };
        let (tx, rx) = channel();
        self.update_rx = Some(rx);
        self.update_phase = UpdatePhase::Downloading { received: 0, total: info.size };
        std::thread::spawn(move || {
            let result = (|| -> Result<PathBuf, String> {
                let url = info.url.trim();
                if !(url.starts_with("https://")
                    || url.starts_with("http://127.0.0.1")
                    || url.starts_with("http://localhost"))
                {
                    return Err("更新下载地址不是 HTTPS。".to_owned());
                }
                let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(180)).build();
                let response = agent.get(url).call().map_err(|error| format!("无法下载更新包：{error}"))?;
                let total = response
                    .header("Content-Length")
                    .and_then(|value| value.parse::<u64>().ok())
                    .filter(|value| *value > 0)
                    .unwrap_or(info.size);
                let mut reader = response.into_reader();
                let mut data = Vec::with_capacity(total.min(16 * 1024 * 1024) as usize);
                let mut buffer = [0u8; 64 * 1024];
                loop {
                    let count = reader.read(&mut buffer).map_err(|error| format!("读取更新包失败：{error}"))?;
                    if count == 0 {
                        break;
                    }
                    data.extend_from_slice(&buffer[..count]);
                    let _ = tx.send(UpdateEvent::Progress(data.len() as u64, total));
                }
                let _ = tx.send(UpdateEvent::Verifying);
                if total > 0 && data.len() as u64 != total {
                    return Err("更新包大小不匹配。".to_owned());
                }
                let digest = format!("{:x}", Sha256::digest(&data));
                if digest != normalize_sha(&info.sha256) {
                    return Err("更新包 SHA-256 校验失败。".to_owned());
                }
                std::thread::sleep(Duration::from_millis(180));
                let dir = prepare_update_dir()?;
                let safe_version: String = info.version.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '-').collect();
                let path = dir.join(format!("CodeZeroCompanion-{safe_version}.exe"));
                fs::write(&path, &data).map_err(|error| format!("无法保存更新包：{error}"))?;
                Ok(path)
            })();
            match result {
                Ok(path) => {
                    let _ = tx.send(UpdateEvent::Ready(path));
                }
                Err(error) => {
                    let _ = tx.send(UpdateEvent::Failed(error));
                }
            }
        });
    }

    fn poll_update(&mut self, ctx: &egui::Context) {
        if let Some(until) = self.post_update_until {
            if Instant::now() >= until {
                self.post_update_until = None;
            }
        }
        if self.update_phase == UpdatePhase::Hidden && self.update_last_check.elapsed() > Duration::from_secs(15 * 60) {
            self.update_check_started = false;
        }
        if !self.update_check_started && self.post_update_until.is_none() {
            self.start_update_check();
        }
        let mut events = Vec::new();
        if let Some(rx) = &self.update_rx {
            while let Ok(event) = rx.try_recv() {
                events.push(event);
            }
        }
        for event in events {
            match event {
                UpdateEvent::Available(info) => {
                    if matches!(self.update_phase, UpdatePhase::Checking) {
                        self.update_info = Some(info);
                        self.update_phase = UpdatePhase::Available;
                        ctx.request_repaint();
                    }
                }
                UpdateEvent::UpToDate | UpdateEvent::CheckFailed => {
                    if matches!(self.update_phase, UpdatePhase::Checking) {
                        self.update_phase = UpdatePhase::Hidden;
                        self.update_check_started = false;
                        self.update_last_check = Instant::now();
                    }
                }
                UpdateEvent::Progress(received, total) => {
                    self.update_phase = UpdatePhase::Downloading { received, total };
                    ctx.request_repaint();
                }
                UpdateEvent::Verifying => {
                    self.update_phase = UpdatePhase::Verifying;
                    ctx.request_repaint();
                }
                UpdateEvent::Ready(path) => {
                    self.update_ready_path = Some(path);
                    self.update_phase = UpdatePhase::Applying;
                    self.update_ready_at = Some(Instant::now() + Duration::from_millis(850));
                    ctx.request_repaint();
                }
                UpdateEvent::Failed(error) => {
                    self.update_phase = UpdatePhase::Error(error);
                    ctx.request_repaint();
                }
            }
        }
        if self.config.auto_update && matches!(self.update_phase, UpdatePhase::Available) {
            self.start_update_download();
        }
        if matches!(self.update_phase, UpdatePhase::Applying) {
            if self.update_ready_at.map(|at| Instant::now() >= at).unwrap_or(false) {
                self.spawn_updater_and_close(ctx);
            }
        }
    }

    fn spawn_updater_and_close(&mut self, ctx: &egui::Context) {
        if self.update_ready_path.is_none() {
            self.update_phase = UpdatePhase::Error("更新包尚未准备好，请重试。".to_owned());
            return;
        }
        let Some(info) = self.update_info.clone() else {
            self.update_phase = UpdatePhase::Error("更新信息丢失，请重试。".to_owned());
            return;
        };
        let Some(new_path) = self.update_ready_path.clone() else { return };
        let target = match std::env::current_exe() {
            Ok(path) => path,
            Err(error) => {
                self.update_phase = UpdatePhase::Error(format!("无法定位当前程序：{error}"));
                return;
            }
        };
        let Some(parent) = new_path.parent() else {
            self.update_phase = UpdatePhase::Error("更新文件路径无效。".to_owned());
            return;
        };
        let helper = parent.join("CodeZeroCompanion-updater.exe");
        if let Err(error) = fs::copy(&target, &helper) {
            self.update_phase = UpdatePhase::Error(format!("无法准备更新程序：{error}"));
            return;
        }
        let mut command = std::process::Command::new(&helper);
        command
            .arg("--apply-update")
            .arg(&target)
            .arg(&new_path)
            .arg(std::process::id().to_string())
            .arg(normalize_sha(&info.sha256));
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x0800_0000);
        }
        match command.spawn() {
            Ok(_) => {
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            Err(error) => {
                self.update_phase = UpdatePhase::Error(format!("无法启动更新程序：{error}"));
            }
        }
    }

    fn update_overlay(&mut self, ctx: &egui::Context) {
        if let Some(until) = self.post_update_until {
            if Instant::now() < until {
                self.post_update_overlay(ctx, until);
                return;
            }
        }
        let visible = matches!(
            self.update_phase,
            UpdatePhase::Available | UpdatePhase::Downloading { .. } | UpdatePhase::Verifying | UpdatePhase::Applying | UpdatePhase::Error(_)
        );
        if !visible {
            return;
        }
        let screen = ctx.screen_rect();
        egui::Area::new(egui::Id::new("cz_update_backdrop"))
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (rect, _response) = ui.allocate_exact_size(screen.size(), Sense::click_and_drag());
                ui.painter().rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(1, 3, 4, 224));
            });
        let mut update_now = false;
        let mut exit_now = false;
        let mut retry = false;
        egui::Window::new("cz_update_dialog")
            .title_bar(false)
            .order(egui::Order::Foreground)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .frame(egui::Frame::none().fill(Color32::from_rgb(4, 4, 5)).stroke(Stroke::new(1.0, accent_dim())).inner_margin(egui::Margin::same(20)))
            .show(ctx, |ui| {
                ui.set_width(620.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("CODE ZERO").font(cz_mono(13.0)).color(INK).strong());
                    ui.label(RichText::new("// SYSTEM UPDATE").font(cz_mono(12.0)).color(FAINT));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(RichText::new(format!("v{} / 自动更新", env!("CARGO_PKG_VERSION"))).font(cz_mono(12.0)).color(FAINT));
                    });
                });
                ui.add_space(3.0);
                dos_rule(ui, LINE_STRONG);
                ui.add_space(10.0);
                match &self.update_phase {
                    UpdatePhase::Available => {
                        let info = self.update_info.clone().unwrap_or(UpdateInfo { version: "?".to_owned(), notes: String::new(), url: String::new(), sha256: String::new(), size: 0 });
                        ui.label(RichText::new("发现新版本").font(cz_mono(26.0)).color(accent()).strong());
                        ui.add_space(3.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("当前").font(cz_mono(12.0)).color(FAINT));
                            ui.label(RichText::new(format!("v{}", env!("CARGO_PKG_VERSION"))).font(cz_mono(12.0)).color(MUTED));
                            ui.add_space(10.0);
                            ui.label(RichText::new("→").font(cz_mono(12.0)).color(FAINT));
                            ui.add_space(10.0);
                            ui.label(RichText::new(format!("v{}", info.version.trim_start_matches('v'))).font(cz_mono(15.0)).color(accent()).strong());
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if info.size > 0 { ui.label(RichText::new(format_size(info.size)).font(cz_mono(12.0)).color(FAINT)); }
                            });
                        });
                        ui.add_space(8.0);
                        if !info.notes.trim().is_empty() {
                            for line in info.notes.lines().take(5) {
                                ui.label(RichText::new(line).font(cz_mono(12.0)).color(MUTED));
                            }
                        }
                        ui.add_space(12.0);
                        ui.horizontal(|ui| {
                            if dos_action_button(ui, "[ 立即更新 ]", true).clicked() {
                                update_now = true;
                            }
                            ui.add_space(10.0);
                            if flat_button(ui, "[ 退出程序 ]", MUTED).clicked() {
                                exit_now = true;
                            }
                        });
                        ui.add_space(7.0);
                        ui.label(RichText::new("不更新将退出程序；当前版本无法继续使用。", ).font(cz_mono(12.0)).color(amber()));
                    }
                    UpdatePhase::Downloading { received, total } => {
                        let total = (*total).max(*received).max(1);
                        let progress = (*received as f32 / total as f32).clamp(0.0, 1.0);
                        ui.label(RichText::new("正在获取更新包").font(cz_mono(24.0)).color(accent()).strong());
                        ui.add_space(4.0);
                        ui.label(RichText::new(format!("v{} // {}", self.update_info.as_ref().map(|i| i.version.clone()).unwrap_or_default(), "A:\\CZ\\UPDATE> DOWNLOAD")).font(cz_mono(12.0)).color(FAINT));
                        ui.add_space(12.0);
                        update_progress_bar(ui, progress, &format!("{} / {}", format_size(*received), format_size(total)));
                        ui.add_space(10.0);
                        ui.label(RichText::new(format!("[ {} ] 建立更新通道 ........ 完成", spinner(ui))).font(cz_mono(12.0)).color(MUTED));
                        ui.label(RichText::new(format!("[ {} ] 接收更新包 ........ {:>3}%", spinner(ui), (progress * 100.0).round() as i32)).font(cz_mono(12.0)).color(accent()));
                        ui.label(RichText::new("[ - ] SHA-256 校验 ........ 等待").font(cz_mono(12.0)).color(FAINT));
                        ui.label(RichText::new("[ - ] 替换程序 ........ 等待").font(cz_mono(12.0)).color(FAINT));
                    }
                    UpdatePhase::Verifying => {
                        ui.label(RichText::new("正在校验更新包").font(cz_mono(24.0)).color(accent()).strong());
                        ui.add_space(6.0);
                        update_progress_bar(ui, 1.0, "SHA-256 / VERIFY");
                        ui.add_space(10.0);
                        ui.label(RichText::new("[ OK ] 建立更新通道").font(cz_mono(12.0)).color(MUTED));
                        ui.label(RichText::new("[ OK ] 接收更新包").font(cz_mono(12.0)).color(MUTED));
                        ui.label(RichText::new("[ .. ] SHA-256 校验").font(cz_mono(12.0)).color(accent()));
                    }
                    UpdatePhase::Applying => {
                        ui.label(RichText::new("更新已就绪，正在重启").font(cz_mono(24.0)).color(accent()).strong());
                        ui.add_space(6.0);
                        update_progress_bar(ui, 1.0, "INSTALL / VERIFY");
                        ui.add_space(10.0);
                        ui.label(RichText::new("[ OK ] 下载完成").font(cz_mono(12.0)).color(MUTED));
                        ui.label(RichText::new("[ OK ] SHA-256 校验通过").font(cz_mono(12.0)).color(MUTED));
                        ui.label(RichText::new(format!("[ {} ] 正在替换程序并重启终端...", spinner(ui))).font(cz_mono(12.0)).color(accent()));
                        ui.label(RichText::new("旧文件会被备份替换，窗口即将关闭。").font(cz_mono(12.0)).color(FAINT));
                    }
                    UpdatePhase::Error(error) => {
                        ui.label(RichText::new("更新失败").font(cz_mono(24.0)).color(SIGNAL).strong());
                        ui.add_space(5.0);
                        ui.label(RichText::new(error).font(cz_mono(12.0)).color(amber()));
                        ui.add_space(12.0);
                        ui.horizontal(|ui| {
                            if dos_action_button(ui, "[ 重试下载 ]", true).clicked() { retry = true; }
                            ui.add_space(10.0);
                            if flat_button(ui, "[ 退出程序 ]", MUTED).clicked() { exit_now = true; }
                        });
                    }
                    _ => {}
                }
                ui.add_space(8.0);
                ui.label(RichText::new("A:\\CZ\\UPDATE> _",).font(cz_mono(12.0)).color(FAINT));
            });
        if update_now {
            self.start_update_download();
        }
        if retry {
            self.start_update_download();
        }
        if exit_now {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
    }

    fn post_update_overlay(&self, ctx: &egui::Context, until: Instant) {
        let screen = ctx.screen_rect();
        egui::Area::new(egui::Id::new("cz_post_update_backdrop"))
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (rect, _response) = ui.allocate_exact_size(screen.size(), Sense::click_and_drag());
                ui.painter().rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(1, 3, 4, 224));
            });
        let left = until.saturating_duration_since(Instant::now());
        let progress = (1.0 - left.as_millis() as f32 / 2400.0).clamp(0.0, 1.0);
        egui::Window::new("cz_post_update_dialog")
            .title_bar(false)
            .order(egui::Order::Foreground)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .frame(egui::Frame::none().fill(Color32::from_rgb(4, 4, 5)).stroke(Stroke::new(1.0, accent_dim())).inner_margin(egui::Margin::same(20)))
            .show(ctx, |ui| {
                ui.set_width(560.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("CODE ZERO").font(cz_mono(13.0)).color(INK).strong());
                    ui.label(RichText::new("// SYSTEM UPDATED").font(cz_mono(12.0)).color(FAINT));
                });
                ui.add_space(3.0);
                dos_rule(ui, LINE_STRONG);
                ui.add_space(12.0);
                ui.label(RichText::new("更新完成").font(cz_mono(28.0)).color(accent()).strong());
                ui.add_space(3.0);
                ui.label(RichText::new(format!("现场终端已更新到 v{}。", env!("CARGO_PKG_VERSION"))).font(cz_mono(12.0)).color(MUTED));
                ui.add_space(12.0);
                update_progress_bar(ui, 1.0, "SYSTEM / READY");
                ui.add_space(10.0);
                ui.label(RichText::new("[ OK ] 旧版本文件已替换").font(cz_mono(12.0)).color(MUTED));
                ui.label(RichText::new("[ OK ] SHA-256 校验通过").font(cz_mono(12.0)).color(MUTED));
                ui.label(RichText::new("[ OK ] 新终端已重新启动").font(cz_mono(12.0)).color(accent()));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("A:\\CZ\\BOOT> _").font(cz_mono(12.0)).color(FAINT));
                    update_scan(ui, progress);
                });
            });
    }

    fn handle_window_resize(&mut self, ctx: &egui::Context) {
        let viewport = ctx.input(|input| input.viewport().clone());
        if viewport.maximized.unwrap_or(false) || viewport.fullscreen.unwrap_or(false) {
            self.resize_drag = None;
            return;
        }
        let Some(pointer) = ctx.input(|input| input.pointer.interact_pos().or(input.pointer.hover_pos())) else {
            if !ctx.input(|input| input.pointer.primary_down()) {
                self.resize_drag = None;
            }
            return;
        };
        let screen = ctx.screen_rect();
        let edge = 8.0;
        let corner = 20.0;
        let left = pointer.x < screen.left() + edge;
        let right = pointer.x > screen.right() - edge;
        let top = pointer.y < screen.top() + edge;
        let bottom = pointer.y > screen.bottom() - edge;
        let near = left || right || top || bottom;
        let cursor = if (left && top) || (right && bottom) {
            egui::CursorIcon::ResizeNwSe
        } else if (right && top) || (left && bottom) {
            egui::CursorIcon::ResizeNeSw
        } else if left || right {
            egui::CursorIcon::ResizeHorizontal
        } else if top || bottom {
            egui::CursorIcon::ResizeVertical
        } else {
            egui::CursorIcon::Default
        };
        if self.resize_drag.is_none() {
            if near {
                ctx.set_cursor_icon(cursor);
            }
            if !near || !ctx.input(|input| input.pointer.primary_pressed()) {
                return;
            }
            let Some(outer) = viewport.outer_rect.or(viewport.inner_rect) else { return };
            let Some(inner) = viewport.inner_rect else { return };
            self.resize_drag = Some(ResizeDrag {
                start_pointer: pointer,
                start_outer_pos: outer.min,
                start_size: inner.size(),
                left,
                right,
                top,
                bottom,
            });
            return;
        }
        if !ctx.input(|input| input.pointer.primary_down()) {
            self.resize_drag = None;
            return;
        }
        let Some(drag) = self.resize_drag else { return };
        ctx.set_cursor_icon(cursor);
        let dx = pointer.x - drag.start_pointer.x;
        let dy = pointer.y - drag.start_pointer.y;
        let mut width = drag.start_size.x;
        let mut height = drag.start_size.y;
        if drag.left { width -= dx; }
        if drag.right { width += dx; }
        if drag.top { height -= dy; }
        if drag.bottom { height += dy; }
        let width = width.max(MIN_WINDOW_WIDTH);
        let height = height.max(MIN_WINDOW_HEIGHT);
        let mut x = drag.start_outer_pos.x;
        let mut y = drag.start_outer_pos.y;
        if drag.left { x += drag.start_size.x - width; }
        if drag.top { y += drag.start_size.y - height; }
        let size = egui::vec2(width, height);
        let pos = egui::pos2(x, y);
        let current_inner = viewport.inner_rect.map(|rect| rect.size()).unwrap_or(egui::Vec2::ZERO);
        let current_outer = viewport.outer_rect.map(|rect| rect.min).unwrap_or(egui::Pos2::ZERO);
        if (size - current_inner).length() > 0.5 || (pos - current_outer).length() > 0.5 {
            ctx.send_viewport_cmd(ViewportCommand::OuterPosition(pos));
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
        }
    }

    fn enforce_min_window(&self, ctx: &egui::Context) {
        let info = ctx.input(|input| input.viewport().clone());
        if info.maximized.unwrap_or(false) || info.fullscreen.unwrap_or(false) {
            return;
        }
        let Some(rect) = info.inner_rect else { return };
        let size = rect.size();
        if size.x + 0.5 < MIN_WINDOW_WIDTH || size.y + 0.5 < MIN_WINDOW_HEIGHT {
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(egui::vec2(
                size.x.max(MIN_WINDOW_WIDTH),
                size.y.max(MIN_WINDOW_HEIGHT),
            )));
        }
    }

    fn maybe_save_geometry(&mut self, ctx: &egui::Context) {
        if self.fullscreen_transition.is_some() { return; }
        if self.geometry_saved_at.elapsed() < Duration::from_millis(650) {
            return;
        }
        let info = ctx.input(|input| input.viewport().clone());
        if info.minimized.unwrap_or(false) {
            return;
        }
        let fullscreen = info.fullscreen.unwrap_or(false);
        self.fullscreen = fullscreen;
        self.config.window_fullscreen = fullscreen;
        if fullscreen {
            save_config(&self.config);
            return;
        }
        let Some(rect) = info.outer_rect.or(info.inner_rect) else { return };
        let maximized = info.maximized.unwrap_or(false);
        let size = rect.size();
        let pos = rect.min;
        if let Some((last_size, last_pos, last_max)) = self.geometry_last {
            let same = (last_size - size).length() < 1.0
                && (last_pos - pos).length() < 1.0
                && last_max == maximized;
            if same {
                return;
            }
        }
        self.geometry_saved_at = Instant::now();
        self.geometry_last = Some((size, pos, maximized));
        self.maximized = maximized;
        self.config.window_maximized = maximized;
        if !maximized {
            self.config.window_pos = Some([pos.x, pos.y]);
            self.config.window_size = Some([size.x.max(MIN_WINDOW_WIDTH), size.y.max(MIN_WINDOW_HEIGHT)]);
        }
        save_config(&self.config);
    }

    fn poll_tray(&mut self, ctx: &egui::Context) {
        if self.tray_icon.is_none() { return; }
        while let Ok(event) = tray_icon::TrayIconEvent::receiver().try_recv() {
            if matches!(event, tray_icon::TrayIconEvent::Click { .. } | tray_icon::TrayIconEvent::DoubleClick { .. }) {
                ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                ctx.send_viewport_cmd(ViewportCommand::Focus);
            }
        }
    }

    fn toggle_fullscreen(&mut self, ctx: &egui::Context) {
        if self.fullscreen_transition.is_some() {
            return;
        }
        let target = !self.fullscreen;
        if target {
            // A maximized Win32 window can ignore the fullscreen request and
            // leave the taskbar strip exposed. Restore to normal first, then
            // apply fullscreen on a later frame so the window state settles.
            self.fullscreen_restore_maximized = self.maximized;
            if self.maximized {
                self.maximized = false;
                self.config.window_maximized = false;
                save_config(&self.config);
                ctx.send_viewport_cmd(ViewportCommand::Maximized(false));
            }
        }
        self.fullscreen = target;
        self.config.window_fullscreen = target;
        save_config(&self.config);
        self.fullscreen_transition = Some(FullscreenTransition {
            target,
            sent: false,
            started: Instant::now(),
            restore_maximized: self.fullscreen_restore_maximized,
        });
        ctx.request_repaint();
        if self.config.neural_ui {
            install_style(ctx);
        }
    }

    fn poll_fullscreen_transition(&mut self, ctx: &egui::Context) {
        let Some(mut transition) = self.fullscreen_transition else { return; };
        let info = ctx.input(|input| input.viewport().clone());
        let actual = info.fullscreen.unwrap_or(false);
        let elapsed = transition.started.elapsed();
        if !transition.sent {
            if elapsed >= Duration::from_millis(140) {
                ctx.send_viewport_cmd(ViewportCommand::Fullscreen(transition.target));
                transition.sent = true;
                self.fullscreen_transition = Some(transition);
            }
            ctx.request_repaint_after(Duration::from_millis(30));
            return;
        }
        if actual == transition.target {
            self.fullscreen = transition.target;
            self.config.window_fullscreen = transition.target;
            if !transition.target {
                if transition.restore_maximized {
                    self.maximized = true;
                    self.config.window_maximized = true;
                    ctx.send_viewport_cmd(ViewportCommand::Maximized(true));
                }
                self.fullscreen_restore_maximized = false;
            }
            self.fullscreen_transition = None;
            save_config(&self.config);
            return;
        }
        if elapsed >= Duration::from_millis(2600) {
            self.fullscreen = actual;
            self.config.window_fullscreen = actual;
            self.fullscreen_transition = None;
            save_config(&self.config);
            return;
        }
        ctx.request_repaint_after(Duration::from_millis(30));
    }

    fn change_theme(&mut self, theme: ThemeKind, ctx: &egui::Context) {
        self.theme = theme;
        self.config.theme = theme;
        save_config(&self.config);
        set_active_palette(theme);
        set_global_font_scale(self.font_scale);
        install_style(ctx);
    }

    fn theme_overlay(&mut self, ctx: &egui::Context) {
        if !self.show_themes { return; }
        let screen = ctx.screen_rect();
        let width = (screen.width() - 80.0).clamp(660.0, 760.0);
        let mut close = false;
        egui::Window::new("视觉系统 / VISUAL SYSTEMS")
            .id(egui::Id::new("cz_theme_picker"))
            .anchor(Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .title_bar(false)
            .resizable(false)
            .collapsible(false)
            .default_width(width)
            .frame(
                egui::Frame::none()
                    .fill(theme_panel())
                    .stroke(Stroke::new(1.0, theme_line()))
                    .inner_margin(egui::Margin::symmetric(18, 16)),
            )
            .show(ctx, |ui| {
                ui.set_width(width);
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new("VISUAL SYSTEMS / 视觉系统").font(cz_mono(12.0)).color(theme_accent()));
                        ui.label(RichText::new("选择你的界面人格。").font(cz_display(28.0)).color(theme_ink()).strong());
                        ui.label(RichText::new("每一套主题都有独立的光线、材质和背景语言，功能与布局保持一致。").font(cz_mono(12.0)).color(theme_muted()));
                    });
                    ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                        if flat_button(ui, "×", theme_muted()).clicked() { close = true; }
                    });
                });
                ui.add_space(8.0);
                ui.painter().line_segment([ui.cursor().left_top(), egui::pos2(ui.cursor().left_top().x + width - 36.0, ui.cursor().left_top().y)], Stroke::new(1.0, theme_line()));
                ui.add_space(9.0);
                egui::Grid::new("cz_theme_grid").num_columns(3).spacing(egui::vec2(12.0, 12.0)).show(ui, |ui| {
                    for (index, kind) in ThemeKind::ALL.iter().enumerate() {
                        let selected = self.theme == *kind;
                        let response = theme_card(ui, *kind, selected);
                        if response.clicked() {
                            self.change_theme(*kind, ctx);
                        }
                        if index % 3 == 2 { ui.end_row(); }
                    }
                });
                ui.add_space(9.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("当前").font(cz_mono(12.0)).color(theme_faint()));
                    ui.label(RichText::new(self.theme.label()).font(cz_mono(12.0)).color(theme_accent()).strong());
                    ui.label(RichText::new("·").font(cz_mono(12.0)).color(theme_faint()));
                    ui.label(RichText::new(self.theme.feature()).font(cz_mono(12.0)).color(theme_muted()));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if flat_button(ui, "关闭 / ESC", theme_muted()).clicked() { close = true; }
                    });
                });
            });
        if close { self.show_themes = false; }
    }

    fn alert_overlay(&mut self, ctx: &egui::Context) {
        let Some(alert) = self.alert.as_ref() else { return; };
        let screen = ctx.screen_rect();
        let age = alert.started.elapsed().as_secs_f32();
        let fade_raw = (age / 0.18).clamp(0.0, 1.0);
        let fade = fade_raw * fade_raw * (3.0 - 2.0 * fade_raw);
        let flicker = if (age * 24.0).sin() > 0.78 { 0.55 } else { 1.0 };
        let tone = alert.kind.tone();
        let alert_backdrop = self.alert_backdrop.clone();
        let mut dismiss = false;
        egui::Area::new(egui::Id::new("cz_alert_backdrop"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (rect, response) = ui.allocate_exact_size(screen.size(), Sense::click());
                let p = ui.painter();
                if let Some(texture) = alert_backdrop.as_ref() {
                    p.image(
                        texture.id(),
                        rect,
                        Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                        Color32::from_rgba_unmultiplied(255, 255, 255, (226.0 * fade) as u8),
                    );
                    p.rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(1, 3, 5, (116.0 * fade) as u8));
                } else {
                    p.rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(1, 3, 5, (232.0 * fade) as u8));
                }
                // Defocused bokeh: small, dim light pools, never large opaque discs.
                for i in 0..6 {
                    let x = screen.left() + screen.width() * bg_hash(i * 31 + 9);
                    let y = screen.top() + screen.height() * bg_hash(i * 47 + 3);
                    let radius = 34.0 + bg_hash(i * 13 + 2) * 72.0;
                    let alpha = ((2.0 + bg_hash(i * 19 + 7) * 3.0) * fade * flicker) as u8;
                    p.circle_filled(egui::pos2(x, y), radius, Color32::from_rgba_unmultiplied(tone.r(), tone.g(), tone.b(), alpha));
                }
                for y in (screen.top() as i32..screen.bottom() as i32).step_by(4) {
                    p.line_segment([egui::pos2(screen.left(), y as f32), egui::pos2(screen.right(), y as f32)], Stroke::new(1.0, Color32::from_rgba_unmultiplied(0, 0, 0, 72)));
                }
                let scan_y = screen.top() + (age * screen.height() * 0.42).rem_euclid(screen.height());
                p.rect_filled(Rect::from_min_max(egui::pos2(screen.left(), scan_y), egui::pos2(screen.right(), scan_y + 2.0)), 0.0, Color32::from_rgba_unmultiplied(tone.r(), tone.g(), tone.b(), 72));
                if response.clicked() && age > 0.35 { dismiss = true; }
            });
        let width = (screen.width() - 120.0).clamp(560.0, 700.0);
        let started = alert.started;
        let kind = alert.kind;
        let title = alert.title.clone();
        let body = alert.body.clone();
        egui::Area::new(egui::Id::new("cz_alert_card"))
            .order(egui::Order::Foreground)
            .anchor(Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                egui::Frame::none()
                    .fill(Color32::from_rgb(5, 12, 15))
                    .stroke(Stroke::new(1.0 + flicker * 0.7, tone))
                    .inner_margin(egui::Margin::symmetric(24, 20))
                    .show(ui, |ui| {
                        ui.set_width(width);
                        let p = ui.painter();
                        let card = ui.max_rect();
                        p.rect_filled(Rect::from_min_max(egui::pos2(card.left(), card.top()), egui::pos2(card.right(), card.top() + 4.0)), 0.0, tone);
                        p.text(egui::pos2(card.left() + 4.0, card.top() - 12.0), Align2::LEFT_BOTTOM, format!("{}  //  PRIORITY OVERRIDE", kind.code()), cz_mono(12.0), bg_alpha(tone, 210));
                        ui.add_space(3.0);
                        ui.label(RichText::new(kind.label()).font(cz_mono(12.0)).color(bg_alpha(tone, 210)));
                        ui.add_space(5.0);
                        ui.label(RichText::new(title).font(cz_display(34.0)).color(bg_alpha(theme_ink(), 245)).strong());
                        ui.add_space(4.0);
                        ui.label(RichText::new(body).font(cz_mono(12.0)).color(bg_alpha(theme_ink_soft(), 205)));
                        ui.add_space(14.0);
                        for (index, line) in [
                            format!("CHANNEL   //  UEE RELAY / CH-08"),
                            format!("SIGNAL    //  {}", kind.code()),
                            format!("TIME      //  {} UTC", Local::now().format("%H:%M:%S")),
                        ].iter().enumerate() {
                            ui.label(RichText::new(line).font(cz_mono(12.0)).color(if index == 1 { bg_alpha(tone, 215) } else { bg_alpha(theme_faint(), 180) }));
                        }
                        ui.add_space(12.0);
                        ui.label(RichText::new("点击任意空白处关闭 / CLICK ANYWHERE TO DISMISS").font(cz_mono(12.0)).color(bg_alpha(theme_faint(), 160)));
                        let _ = started;
                        let _ = age;
                    });
            });
        if ctx.input(|input| input.key_pressed(egui::Key::Escape)) { dismiss = true; }
        if dismiss { self.alert = None; }
        ctx.request_repaint_after(Duration::from_millis(16));
    }

    fn settings_overlay(&mut self, ctx: &egui::Context) {
        if !self.show_settings { return; }
        let screen = ctx.screen_rect();
        let width = (screen.width() - 80.0).clamp(680.0, 800.0);
        let height = (screen.height() - 110.0).clamp(500.0, 680.0);
        let mut close = false;
        egui::Window::new("系统设置 / SYSTEM SETTINGS")
            .id(egui::Id::new("cz_settings"))
            .anchor(Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .title_bar(false)
            .resizable(false)
            .collapsible(false)
            .default_width(width)
            .frame(egui::Frame::none().fill(modal_fill()).stroke(Stroke::new(1.0, accent_dim())).inner_margin(egui::Margin::symmetric(18, 14)))
            .show(ctx, |ui| {
                ui.set_width(width);
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new("SYSTEM SETTINGS / 终端设置").font(cz_mono(12.0)).color(theme_accent()));
                        ui.label(RichText::new("自定义你的现场终端").font(cz_display(28.0)).color(theme_ink()).strong());
                        ui.label(RichText::new("外观、声音、播报、警告和自动更新。").font(cz_mono(12.0)).color(theme_muted()));
                    });
                    ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                        if flat_button(ui, "×", theme_muted()).clicked() { close = true; }
                    });
                });
                ui.add_space(7.0);
                ui.painter().line_segment([ui.cursor().left_top(), egui::pos2(ui.cursor().left_top().x + width - 36.0, ui.cursor().left_top().y)], Stroke::new(1.0, theme_line()));
                ui.add_space(8.0);
                let tabs = ["外观 / APPEARANCE", "声音 / AUDIO", "警告 / ALERTS", "更新 / UPDATES"];
                ui.horizontal(|ui| {
                    for (index, label) in tabs.iter().enumerate() {
                        let active = self.settings_tab as usize == index;
                        if flat_button(ui, label, if active { theme_accent() } else { theme_faint() }).clicked() {
                            self.settings_tab = index as u8;
                        }
                    }
                });
                ui.add_space(8.0);
                egui::ScrollArea::vertical().max_height(height - 150.0).show(ui, |ui| {
                    match self.settings_tab {
                        0 => {
                            ui.label(RichText::new("主题 / THEME").font(cz_mono(12.0)).color(theme_faint()));
                            egui::Grid::new("cz_settings_themes").num_columns(4).spacing(egui::vec2(8.0, 8.0)).show(ui, |ui| {
                                for (index, kind) in ThemeKind::ALL.iter().enumerate() {
                                    let selected = self.theme == *kind;
                                    if flat_button(ui, kind.short(), if selected { theme_accent() } else { theme_muted() }).clicked() {
                                        self.change_theme(*kind, ctx);
                                    }
                                    if index % 4 == 3 { ui.end_row(); }
                                }
                            });
                            ui.add_space(12.0);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("字号").font(cz_mono(12.0)).color(theme_faint()));
                                if flat_button(ui, "−", theme_accent()).clicked() { self.adjust_font_scale(-0.05, ctx); }
                                ui.label(RichText::new(format!("{}%", self.font_percent())).font(cz_mono(12.0)).color(theme_ink()));
                                if flat_button(ui, "+", theme_accent()).clicked() { self.adjust_font_scale(0.05, ctx); }
                                ui.add_space(18.0);
                                ui.label(RichText::new("界面密度").font(cz_mono(12.0)).color(theme_faint()));
                                if flat_button(ui, "−", theme_accent()).clicked() { self.config.density = clamp_density(self.config.density - 0.05); set_global_density(self.config.density); install_style(ctx); }
                                ui.label(RichText::new(format!("{}%", (self.config.density * 100.0).round() as i32)).font(cz_mono(12.0)).color(theme_ink()));
                                if flat_button(ui, "+", theme_accent()).clicked() { self.config.density = clamp_density(self.config.density + 0.05); set_global_density(self.config.density); install_style(ctx); }
                            });
                            ui.add_space(10.0);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("电影级场景背景").font(cz_mono(12.0)).color(theme_muted()));
                                if flat_button(ui, if self.config.cinematic { "开启" } else { "关闭" }, if self.config.cinematic { theme_accent() } else { theme_faint() }).clicked() {
                                    self.config.cinematic = !self.config.cinematic;
                                    save_config(&self.config);
                                }
                            });
                            ui.add_space(12.0);
                            ui.label(RichText::new("自定义颜色 / CUSTOM PALETTE").font(cz_mono(12.0)).color(theme_faint()));
                            ui.label(RichText::new("输入 #RRGGBB；留空使用当前主题颜色。").font(cz_mono(12.0)).color(theme_muted()));
                            egui::Grid::new("cz_settings_colors").num_columns(2).spacing(egui::vec2(12.0, 6.0)).show(ui, |ui| {
                                let fields = [
                                    ("主色 / ACCENT", &mut self.config.accent_hex),
                                    ("琥珀 / AMBER", &mut self.config.amber_hex),
                                    ("背景 / BG", &mut self.config.bg_hex),
                                    ("面板 / PANEL", &mut self.config.panel_hex),
                                    ("文字 / INK", &mut self.config.ink_hex),
                                ];
                                for (label, value) in fields {
                                    ui.label(RichText::new(label).font(cz_mono(12.0)).color(theme_muted()));
                                    ui.add(egui::TextEdit::singleline(value).desired_width(180.0).font(cz_mono(12.0)).hint_text("#RRGGBB"));
                                    ui.end_row();
                                }
                            });
                            ui.horizontal(|ui| {
                                if flat_button(ui, "[ 应用颜色 ]", theme_accent()).clicked() {
                                    apply_custom_colors_from_config(&self.config);
                                    install_style(ctx);
                                }
                                if flat_button(ui, "[ 恢复主题色 ]", theme_muted()).clicked() {
                                    self.config.accent_hex.clear(); self.config.amber_hex.clear(); self.config.bg_hex.clear(); self.config.panel_hex.clear(); self.config.ink_hex.clear();
                                    apply_custom_colors_from_config(&self.config);
                                    install_style(ctx);
                                }
                            });
                        }
                        1 => {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("提示音效").font(cz_mono(12.0)).color(theme_muted()));
                                if flat_button(ui, if self.sound_enabled { "开启" } else { "关闭" }, if self.sound_enabled { theme_accent() } else { theme_faint() }).clicked() { self.toggle_sound(); }
                            });
                            ui.add_space(8.0);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("AI 语音播报").font(cz_mono(12.0)).color(theme_muted()));
                                if flat_button(ui, if self.config.voice_enabled { "开启" } else { "关闭" }, if self.config.voice_enabled { theme_accent() } else { theme_faint() }).clicked() {
                                    self.config.voice_enabled = !self.config.voice_enabled;
                                }
                            });
                            ui.add_space(8.0);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("音量").font(cz_mono(12.0)).color(theme_faint()));
                                if flat_button(ui, "−", theme_accent()).clicked() { self.config.voice_volume = self.config.voice_volume.saturating_sub(5).max(10); }
                                ui.label(RichText::new(format!("{}%", self.config.voice_volume)).font(cz_mono(12.0)).color(theme_ink()));
                                if flat_button(ui, "+", theme_accent()).clicked() { self.config.voice_volume = self.config.voice_volume.saturating_add(5).min(100); }
                                ui.add_space(18.0);
                                ui.label(RichText::new("语速").font(cz_mono(12.0)).color(theme_faint()));
                                if flat_button(ui, "−", theme_accent()).clicked() { self.config.voice_rate = (self.config.voice_rate - 1).max(-10); }
                                ui.label(RichText::new(format!("{:+}", self.config.voice_rate)).font(cz_mono(12.0)).color(theme_ink()));
                                if flat_button(ui, "+", theme_accent()).clicked() { self.config.voice_rate = (self.config.voice_rate + 1).min(10); }
                            });
                            ui.add_space(8.0);
                            ui.label(RichText::new("语音名称").font(cz_mono(12.0)).color(theme_faint()));
                            ui.add(egui::TextEdit::singleline(&mut self.config.voice_name).desired_width(320.0).font(cz_mono(12.0)).hint_text("留空自动选择中文语音，例如 Microsoft Huihui"));
                            ui.add_space(6.0);
                            if flat_button(ui, "[ 试听语音 ]", theme_accent()).clicked() {
                                self.speak("现场终端语音播报已接入。新的救援信号等待响应。");
                            }
                        }
                        2 => {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("警告弹窗").font(cz_mono(12.0)).color(theme_muted()));
                                if flat_button(ui, if self.config.alerts_enabled { "开启" } else { "关闭" }, if self.config.alerts_enabled { theme_accent() } else { theme_faint() }).clicked() {
                                    self.config.alerts_enabled = !self.config.alerts_enabled;
                                }
                            });
                            ui.add_space(8.0);
                            ui.label(RichText::new("测试不同类型").font(cz_mono(12.0)).color(theme_faint()));
                            for kind in AlertKind::all() {
                                if flat_button(ui, kind.label(), kind.tone()).clicked() {
                                    self.alert = Some(AlertPopup { kind, title: kind.label().to_owned(), body: "这是一个现场终端警告弹窗测试。点击任意空白处关闭。".to_owned(), started: Instant::now() });
                                }
                            }
                            ui.add_space(8.0);
                            ui.label(RichText::new("弹窗风格会跟随主题、告警类型和闪烁动画变化。").font(cz_mono(12.0)).color(theme_muted()));
                        }
                        _ => {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("自动更新").font(cz_mono(12.0)).color(theme_muted()));
                                if flat_button(ui, if self.config.auto_update { "全自动" } else { "手动确认" }, if self.config.auto_update { theme_accent() } else { theme_faint() }).clicked() {
                                    self.config.auto_update = !self.config.auto_update;
                                }
                            });
                            ui.add_space(8.0);
                            ui.label(RichText::new(format!("当前版本 v{}", env!("CARGO_PKG_VERSION"))).font(cz_mono(12.0)).color(theme_ink()));
                            ui.label(RichText::new("检测到 GitHub 新版本后，会下载、校验、替换旧程序并自动重启。").font(cz_mono(12.0)).color(theme_muted()));
                            ui.add_space(10.0);
                            if flat_button(ui, "[ 立即检查更新 ]", theme_accent()).clicked() {
                                self.update_check_started = false;
                                self.update_last_check = Instant::now() - Duration::from_secs(3600);
                                self.update_phase = UpdatePhase::Hidden;
                            }
                        }
                    }
                });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("A:\\CZ\\SETTINGS> _").font(cz_mono(12.0)).color(theme_faint()));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if flat_button(ui, "关闭 / ESC", theme_muted()).clicked() { close = true; }
                    });
                });
            });
        if close {
            self.show_settings = false;
            self.config.accent_hex = self.config.accent_hex.trim().to_owned();
            save_config(&self.config);
        }
    }

    fn user_name(&self) -> String {
        self.dashboard.as_ref().and_then(|value| value.get("user")).and_then(|value| value.get("callsign")).and_then(|value| value.as_str()).unwrap_or("扫描中").to_owned()
    }

    fn user_role(&self) -> String {
        self.dashboard.as_ref().and_then(|value| value.get("user")).and_then(|value| value.get("role")).and_then(|value| value.as_str()).unwrap_or("member").to_owned()
    }

    fn link_screen(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(Color32::TRANSPARENT))
            .show(ctx, |ui| {
                let screen = ctx.screen_rect();
                let width = (screen.width() - 64.0).clamp(560.0, 760.0);
                let time = ui.input(|input| input.time) as f32;
                let boot_age = Local::now()
                    .signed_duration_since(self.started)
                    .num_milliseconds()
                    .max(0) as f32 / 1000.0;
                let blink = (time * 1.8).fract() < 0.55;
                let compact = screen.height() < 700.0 || font_scale() > 1.15;

                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    ui.add_space(18.0);
                    ui.label(RichText::new("C:\\CZ\\COMPANION>").font(cz_mono(12.0)).color(accent_dim()));
                    ui.add_space(10.0);
                    ui.label(RichText::new("救援行动网络 / 安全接入终端").font(cz_mono(12.0)).color(MUTED));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_space(18.0);
                        ui.label(RichText::new("本地认证模式").font(cz_mono(12.0)).color(FAINT));
                    });
                });
                ui.add_space(6.0);
                dos_rule(ui, accent_dim());

                let panel_h_guess = if compact { 430.0 } else { 500.0 };
                let top = ((ui.available_height() - panel_h_guess) * 0.42).max(8.0).min(96.0);
                ui.add_space(top);
                ui.vertical_centered(|ui| {
                    let panel_width = width.min(ui.available_width() - 28.0);
                    let frame = egui::Frame::none()
                        .fill(Color32::from_rgb(4, 4, 5))
                        .stroke(Stroke::new(1.0, accent_dim()))
                        .inner_margin(egui::Margin::same(20));
                    let frame_response = frame.show(ui, |ui| {
                        ui.set_width(panel_width);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("CODE ZERO").font(cz_mono(14.0)).color(INK).strong());
                            ui.label(RichText::new("// 现场终端").font(cz_mono(12.0)).color(FAINT));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(RichText::new(format!("v{}  //  安全接入", env!("CARGO_PKG_VERSION"))).font(cz_mono(12.0)).color(FAINT));
                            });
                        });
                        ui.add_space(4.0);
                        dos_rule(ui, LINE_STRONG);
                        ui.add_space(17.0);
                        ui.label(RichText::new("接入救援网络").font(cz_mono(if compact { 23.0 } else { 29.0 })).color(INK).strong());
                        ui.label(RichText::new("现场终端 / 安全接入 // 需要网站个人档案生成的令牌").font(cz_mono(12.0)).color(MUTED));
                        ui.add_space(12.0);

                        let boot_lines = [
                            "[ 正常 ] 内存检测 ........ 640K",
                            "[ 正常 ] 救援中继 ........ 已连接",
                            "[ 正常 ] 加密模块 ........ 已加载",
                            if self.token_input.trim().is_empty() { "[ 等待 ] 身份令牌 ........ 未接入" } else { "[ 就绪 ] 身份令牌 ........ 已输入" },
                        ];
                        let reveal = ((boot_age * 6.0) as usize).min(boot_lines.len());
                        let show = if compact { 2.min(reveal) } else { reveal };
                        for line in boot_lines.iter().take(show) {
                            ui.label(RichText::new(*line).font(cz_mono(12.0)).color(if line.starts_with("[ 等待 ]") { amber() } else { MUTED }));
                        }
                        if show == 0 {
                            ui.label(RichText::new("正在初始化本地终端...").font(cz_mono(12.0)).color(FAINT));
                        }
                        ui.add_space(10.0);
                        dos_rule(ui, LINE_STRONG);
                        ui.add_space(9.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("C:\\CZ\\COMPANION>").font(cz_mono(13.0)).color(accent_dim()));
                            ui.label(RichText::new("接入令牌").font(cz_mono(13.0)).color(accent()));
                            if blink {
                                ui.label(RichText::new("█").font(cz_mono(13.0)).color(accent()));
                            }
                        });
                        ui.add_space(3.0);
                        ui.label(RichText::new("把网站个人档案中生成的令牌填入下方，按回车或点执行。").font(cz_mono(12.0)).color(MUTED));
                        ui.add_space(6.0);
                        let checking = self.auth_phase == AuthPhase::Checking;
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("令牌 >").font(cz_mono(13.0)).color(accent_dim()));
                            let button_width = 126.0;
                            let input_width = (ui.available_width() - button_width - 14.0).max(120.0);
                            let response = ui.add_sized(
                                [input_width, 30.0],
                                egui::TextEdit::singleline(&mut self.token_input)
                                    .font(cz_mono(14.0))
                                    .hint_text("czc_..."),
                            );
                            if self.token_input.trim().is_empty() && !response.has_focus() {
                                response.request_focus();
                            }
                            if response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)) {
                                self.begin_auth();
                            }
                            ui.add_space(8.0);
                            if dos_action_button(ui, "[ 执行接入 ]", !checking).clicked() && !checking {
                                self.begin_auth();
                            }
                        });
                        if let Some(error) = &self.auth_error {
                            ui.add_space(5.0);
                            ui.label(RichText::new(format!("[错误] {error}")).font(cz_mono(12.0)).color(SIGNAL));
                        }
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(if checking { "[ 正在校验令牌 ]" } else { "[ 回车 ] 执行" }).font(cz_mono(12.0)).color(if checking { amber() } else { FAINT }));
                            ui.add_space(12.0);
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(RichText::new(if blink { "●" } else { "○" }).font(cz_mono(12.0)).color(accent_dim()));
                                ui.add_space(10.0);
                                ui.label(RichText::new("令牌认证 // 本地执行").font(cz_mono(12.0)).color(FAINT));
                            });
                        });
                        ui.add_space(7.0);
                        ui.label(RichText::new("没有令牌？登录 cz.cltbbs.com → 成员档案 → 现场终端，生成后只显示一次。").font(cz_mono(12.0)).color(FAINT));
                        ui.add_space(3.0);
                        ui.label(RichText::new("提示：令牌只保存在本机配置，服务端仅保存摘要。").font(cz_mono(12.0)).color(FAINT));
                        ui.add_space(10.0);
                        dos_rule(ui, LINE_STRONG);
                        ui.add_space(5.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("本地认证 // 单次校验").font(cz_mono(12.0)).color(FAINT));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(RichText::new("安全接入 // 令牌认证").font(cz_mono(12.0)).color(FAINT));
                            });
                        });
                    });
                    let rect = frame_response.response.rect;
                    let plus_color = accent_dim();
                    for (pos, align) in [
                        (rect.left_top(), Align2::LEFT_TOP),
                        (rect.right_top(), Align2::RIGHT_TOP),
                        (rect.left_bottom(), Align2::LEFT_BOTTOM),
                        (rect.right_bottom(), Align2::RIGHT_BOTTOM),
                    ] {
                        ui.painter().text(pos, align, "+", cz_mono(15.0), plus_color);
                    }
                });

                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    ui.add_space(18.0);
                    let boot_status = if self.auth_phase == AuthPhase::Checking { "正在校验令牌..." } else if self.token_input.trim().is_empty() { "等待令牌输入" } else { "令牌已输入，等待执行" };
                    ui.label(RichText::new(format!("C:\\CZ\\COMPANION> {boot_status}")).font(cz_mono(12.0)).color(FAINT));
                    if blink {
                        ui.label(RichText::new("_").font(cz_mono(12.0)).color(accent()));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_space(18.0);
                        ui.label(RichText::new("CODE ZERO / 现场终端").font(cz_mono(12.0)).color(FAINT));
                    });
                });
            });
    }

    fn auth_overlay_active(&self) -> bool {
        match self.auth_phase {
            AuthPhase::Checking => true,
            AuthPhase::Granted => !self.linked,
            AuthPhase::Failed => self.failed_at.map(|started| started.elapsed() < Duration::from_millis(2400)).unwrap_or(false),
            AuthPhase::Token => false,
        }
    }

    fn neural_auth_sequence(&self, ctx: &egui::Context) {
        if !self.auth_overlay_active() { return; }
        let (stage, started) = match self.auth_phase {
            AuthPhase::Checking => (neural_ui::AuthStage::Checking, self.auth_started),
            AuthPhase::Granted => (neural_ui::AuthStage::Granted, self.entrance_started),
            AuthPhase::Failed => (neural_ui::AuthStage::Failed, self.failed_at),
            AuthPhase::Token => return,
        };
        let elapsed = started.map(|started| started.elapsed().as_secs_f32()).unwrap_or(0.0);
        neural_ui::paint_auth_sequence(
            ctx,
            stage,
            elapsed,
            self.auth_error.as_deref(),
            &self.user_name(),
        );
    }

    fn auth_overlay(&mut self, ctx: &egui::Context) {
        if !self.auth_overlay_active() { return; }
        let now = Instant::now();
        let checking = self.auth_phase == AuthPhase::Checking;
        let granted = self.auth_phase == AuthPhase::Granted && !self.linked;
        let failed = self.auth_phase == AuthPhase::Failed;
        let started = if granted {
            self.entrance_started
        } else if failed {
            self.failed_at
        } else {
            self.auth_started
        }.unwrap_or(now);
        let elapsed = started.elapsed().as_secs_f32();
        let phase = (elapsed / 1.7).clamp(0.0, 1.0);
        let eased = 1.0 - (1.0 - phase).powi(3);
        let color = if failed { danger() } else if granted { accent() } else { amber() };
        let rect = ctx.screen_rect();
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("cz_auth_overlay")));

        // Opaque, cold optical surface. The link card is deliberately not
        // rendered underneath this sequence.
        painter.rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(2, 5, 7, 242));
        for band in 0..24 {
            let f = band as f32 / 23.0;
            let alpha = if f < 0.5 { (3.0 * f * 2.0) as u8 } else { (3.0 * (1.0 - f) * 2.0) as u8 };
            let y0 = rect.top() + rect.height() * f;
            painter.rect_filled(Rect::from_min_max(egui::pos2(rect.left(), y0), egui::pos2(rect.right(), y0 + rect.height() / 23.0 + 1.0)), 0.0, Color32::from_rgba_unmultiplied(1, 3, 5, alpha));
        }
        // A restrained radial wash behind the seal.
        let center_base = rect.center() + egui::vec2(0.0, -16.0);
        for ring in (1..=6).rev() {
            painter.circle_filled(center_base, 46.0 + ring as f32 * 28.0, Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 1));
        }
        // Fine scanlines and two sweep beams.
        let mut y = rect.top();
        while y < rect.bottom() {
            painter.line_segment([egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)], Stroke::new(0.5, Color32::from_rgba_unmultiplied(0, 0, 0, 10)));
            y += 4.0;
        }
        let beam_y = rect.top() + ((now.elapsed().as_secs_f32() * 52.0) % (rect.height() + 160.0)) - 80.0;
        for i in 0..8 {
            let alpha = if i < 4 { (i as u8 + 1) * 2 } else { (8 - i as u8) * 2 };
            painter.line_segment([egui::pos2(rect.left(), beam_y + i as f32 * 2.0), egui::pos2(rect.right(), beam_y + i as f32 * 2.0)], Stroke::new(0.8, Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)));
        }

        let shake = if failed {
            let fade = (1.0 - elapsed / 2.4).max(0.0);
            egui::vec2((elapsed * 38.0).sin() * 6.0 * fade, (elapsed * 61.0).cos() * 2.0 * fade)
        } else {
            egui::Vec2::ZERO
        };
        let c = center_base + shake;
        let ring_scale = if granted { 0.88 + 0.12 * eased } else if failed { 1.0 + ((elapsed * 9.0).sin().abs() * 0.008) } else { 1.0 };
        let base_r = 204.0 * ring_scale;
        let spin = now.elapsed().as_secs_f32() * (if failed { 0.18 } else { 0.42 });
        let tick_color = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 42);
        let dim = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 16);

        // Outer instrument rings.
        for i in 0..3 {
            painter.circle_stroke(c, base_r + i as f32 * 13.0, Stroke::new(0.8, if i == 0 { tick_color } else { dim }));
        }
        for i in 0..72 {
            let a = i as f32 / 72.0 * std::f32::consts::TAU + spin * 0.12;
            let long = i % 6 == 0;
            let inner = base_r + if long { 3.0 } else { 8.0 };
            painter.line_segment([
                c + Vec2::new(a.cos() * inner, a.sin() * inner),
                c + Vec2::new(a.cos() * (base_r + 20.0), a.sin() * (base_r + 20.0)),
            ], Stroke::new(if long { 1.0 } else { 0.6 }, Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), if long { 80 } else { 34 })));
        }
        for segment in 0..36 {
            let a0 = segment as f32 / 36.0 * std::f32::consts::TAU + spin;
            let a1 = a0 + 0.045;
            let alpha = if segment % 3 == 0 { 72 } else { 30 };
            let mut pts = Vec::with_capacity(6);
            for i in 0..=4 {
                let a = a0 + (a1 - a0) * i as f32 / 4.0;
                pts.push(c + Vec2::new(a.cos() * (base_r + 32.0), a.sin() * (base_r + 32.0)));
            }
            painter.add(egui::Shape::line(pts, Stroke::new(1.4, Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha))));
        }
        // Rotating acquisition sweep.
        let sweep = now.elapsed().as_secs_f32() * 0.75;
        for trail in 0..14 {
            let a = sweep - trail as f32 * 0.035;
            let alpha = (48u8).saturating_sub(trail as u8 * 3);
            painter.line_segment([
                c + Vec2::new(a.cos() * 118.0, a.sin() * 118.0),
                c + Vec2::new(a.cos() * (base_r - 2.0), a.sin() * (base_r - 2.0)),
            ], Stroke::new(0.8, Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)));
        }
        // Inner reticle.
        painter.circle_stroke(c, 82.0, Stroke::new(0.7, dim));
        painter.circle_stroke(c, 101.0, Stroke::new(0.6, dim));
        for tick in 0..12 {
            let a = tick as f32 / 12.0 * std::f32::consts::TAU;
            painter.line_segment([
                c + Vec2::new(a.cos() * 82.0, a.sin() * 82.0),
                c + Vec2::new(a.cos() * (if tick % 3 == 0 { 96.0 } else { 90.0 }), a.sin() * (if tick % 3 == 0 { 96.0 } else { 90.0 })),
            ], Stroke::new(0.7, tick_color));
        }
        // Outer corner brackets.
        for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let p = c + Vec2::new(sx * (base_r + 48.0), sy * (base_r + 48.0));
            painter.line_segment([p, p + Vec2::new(-sx * 22.0, 0.0)], Stroke::new(1.0, tick_color));
            painter.line_segment([p, p + Vec2::new(0.0, -sy * 16.0)], Stroke::new(1.0, tick_color));
        }

        // State sigil.
        let sigil = c + egui::vec2(0.0, -106.0);
        if granted {
            painter.circle_stroke(sigil, 17.0, Stroke::new(1.2, color));
            painter.line_segment([sigil + egui::vec2(-8.0, 1.0), sigil + egui::vec2(-2.0, 7.0)], Stroke::new(2.0, color));
            painter.line_segment([sigil + egui::vec2(-2.0, 7.0), sigil + egui::vec2(9.0, -7.0)], Stroke::new(2.0, color));
        } else if failed {
            let top = sigil + egui::vec2(0.0, -14.0);
            let left = sigil + egui::vec2(-15.0, 12.0);
            let right = sigil + egui::vec2(15.0, 12.0);
            painter.add(egui::Shape::closed_line(vec![top, right, left], Stroke::new(1.6, color)));
            painter.line_segment([sigil + egui::vec2(0.0, -5.0), sigil + egui::vec2(0.0, 4.0)], Stroke::new(2.0, color));
            painter.circle_filled(sigil + egui::vec2(0.0, 9.0), 1.4, color);
        } else {
            let arc_t = now.elapsed().as_secs_f32() * 3.2;
            for i in 0..12 {
                let a = arc_t - i as f32 * 0.10;
                let alpha = 150u8.saturating_sub(i as u8 * 11);
                painter.circle_filled(sigil + Vec2::new(a.cos() * 16.0, a.sin() * 16.0), 1.2, Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha));
            }
        }

        let title = if granted { "接入成功" } else if failed { "接入被拒绝" } else { "正在认证" };
        let zh = if granted {
            "接入成功 · 现场终端已解锁"
        } else if failed {
            "认证失败 · 令牌已被拒绝"
        } else {
            "正在校验 令牌与设备链路"
        };
        let intl = if granted {
            "身份已验证 / 网络链路在线"
        } else if failed {
            "认证失败 / 需要重新接入"
        } else {
            "正在校验令牌 / 等待中继回应"
        };
        let status = if granted {
            "身份已验证 // 网络链路在线"
        } else if failed {
            "令牌被拒绝 // 需要重试"
        } else {
            "令牌摘要校验 // 边缘中继 07"
        };
        let title_alpha = if granted { (120.0 + 135.0 * eased) as u8 } else { 255 };
        let title_color = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), title_alpha);
        let title_pos = c + egui::vec2(0.0, -43.0);
        // Soft double-exposure glow behind the main lettering.
        for (dx, dy, alpha) in [(-1.5, 0.0, 20u8), (1.5, 0.0, 20u8), (0.0, 1.5, 16u8)] {
            painter.text(title_pos + egui::vec2(dx, dy), Align2::CENTER_CENTER, title, cz_display(34.0), Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha));
        }
        painter.text(title_pos, Align2::CENTER_CENTER, title, cz_display(34.0), title_color);
        painter.text(c + egui::vec2(0.0, -7.0), Align2::CENTER_CENTER, zh, cz_mono(15.0), INK);
        painter.text(c + egui::vec2(0.0, 20.0), Align2::CENTER_CENTER, intl, cz_mono(12.0), MUTED);
        painter.text(c + egui::vec2(0.0, 44.0), Align2::CENTER_CENTER, status, cz_mono(12.0), Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 190));
        if failed {
            if let Some(error) = &self.auth_error {
                let clipped: String = error.chars().take(82).collect();
                painter.text(c + egui::vec2(0.0, 66.0), Align2::CENTER_CENTER, clipped, cz_mono(12.0), Color32::from_rgba_unmultiplied(255, 210, 190, 180));
            }
        }

        // Segmentation progress strip.
        let bar_w = 360.0;
        let bar = Rect::from_center_size(c + egui::vec2(0.0, 100.0), egui::vec2(bar_w, 4.0));
        let progress = if granted { eased } else if failed { (1.0 - (elapsed / 2.4)).max(0.16) } else { 0.25 + ((now.elapsed().as_secs_f32() * 0.8).sin() * 0.5 + 0.5) * 0.5 };
        painter.rect_filled(bar, 0.0, Color32::from_rgba_unmultiplied(255, 255, 255, 12));
        for seg in 0..24 {
            let x0 = bar.left() + bar.width() * seg as f32 / 24.0 + 1.0;
            let x1 = bar.left() + bar.width() * (seg + 1) as f32 / 24.0 - 1.0;
            let lit = (seg as f32 / 24.0) < progress;
            painter.rect_filled(Rect::from_min_max(egui::pos2(x0, bar.top()), egui::pos2(x1, bar.bottom())), 0.0, Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), if lit { 190 } else { 24 }));
        }
        painter.text(bar.left_top() + egui::vec2(0.0, 10.0), Align2::LEFT_TOP, if granted { "链路已建立" } else if failed { "链路已终止" } else { "等待中继" }, cz_mono(12.0), FAINT);
        painter.text(bar.right_top() + egui::vec2(0.0, 10.0), Align2::RIGHT_TOP, if granted { "100.00%" } else if failed { "已拒绝" } else { "握手中" }, cz_mono(12.0), color);

        // Side telemetry columns.
        let left_x = c.x - base_r - 76.0;
        let right_x = c.x + base_r + 76.0;
        let side = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 66);
        let side_dim = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 34);
        let identity_name = if failed || self.user_name() == "扫描中" { "未识别".to_owned() } else { self.user_name() };
        let rows_left = vec![
            "身份 / ".to_owned() + &identity_name,
            "RSI / 已验证".to_owned(),
            "设备 / 现场终端".to_owned(),
            "中继 / 边缘 08".to_owned(),
            "模式 / 安全".to_owned(),
        ];
        let token_tail = self.token_input.trim().trim_start_matches("czc_").chars().take(8).collect::<String>();
        let rows_right: Vec<String> = if failed {
            vec!["令牌 / 已拒绝", "摘要 / SHA-256", "重试 / 需要", "会话 / 已拒绝", "状态 / 已锁定"].into_iter().map(str::to_owned).collect()
        } else if granted {
            vec!["令牌 / czc_".to_owned() + &token_tail, "摘要 / SHA-256".to_owned(), "中继 / 边缘 08".to_owned(), "会话 / 已建立".to_owned(), "状态 / 已授权".to_owned()]
        } else {
            vec!["令牌 / czc_".to_owned() + &token_tail, "摘要 / SHA-256".to_owned(), "中继 / 等待".to_owned(), "会话 / 等待".to_owned(), "状态 / 校验中".to_owned()]
        };
        for (i, row) in rows_left.iter().enumerate() {
            let y = c.y - 76.0 + i as f32 * 26.0;
            painter.text(egui::pos2(left_x, y), Align2::LEFT_CENTER, row.clone(), cz_mono(12.0), if i == 0 { side } else { side_dim });
        }
        for (i, row) in rows_right.iter().enumerate() {
            let y = c.y - 76.0 + i as f32 * 26.0;
            painter.text(egui::pos2(right_x, y), Align2::RIGHT_CENTER, row.clone(), cz_mono(12.0), if i == 0 { side } else { side_dim });
        }
        // Vertical rails and registration marks along the telemetry columns.
        painter.line_segment([egui::pos2(left_x - 12.0, c.y - 94.0), egui::pos2(left_x - 12.0, c.y + 22.0)], Stroke::new(0.6, side_dim));
        painter.line_segment([egui::pos2(right_x + 12.0, c.y - 94.0), egui::pos2(right_x + 12.0, c.y + 22.0)], Stroke::new(0.6, side_dim));
        for tick in 0..6 {
            let yy = c.y - 94.0 + tick as f32 * 23.0;
            painter.line_segment([egui::pos2(left_x - 12.0, yy), egui::pos2(left_x - 5.0, yy)], Stroke::new(0.6, side_dim));
            painter.line_segment([egui::pos2(right_x + 5.0, yy), egui::pos2(right_x + 12.0, yy)], Stroke::new(0.6, side_dim));
        }

        // Failure glitch bars; success particles.
        if failed {
            let fade = (1.0 - elapsed / 2.4).max(0.0);
            for bar in 0..5 {
                let by = rect.top() + rect.height() * (0.15 + bg_hash(bar * 17 + 4) * 0.7);
                let x = rect.left() + bg_hash(bar * 11 + 9) * rect.width();
                let w = 80.0 + bg_hash(bar * 23 + 5) * 280.0;
                let shift = ((elapsed * 19.0 + bar as f32).sin() * 18.0 * fade) as f32;
                painter.rect_filled(Rect::from_min_size(egui::pos2(x + shift, by), egui::vec2(w, 1.0)), 0.0, Color32::from_rgba_unmultiplied(255, 60, 40, (fade * 34.0) as u8));
            }
        } else if granted {
            for i in 0..28u32 {
                let a = bg_hash(i * 7 + 3) * std::f32::consts::TAU;
                let speed = 40.0 + bg_hash(i * 13) * 90.0;
                let r = 12.0 + elapsed * speed;
                if r > base_r + 30.0 { continue; }
                let p = c + Vec2::new(a.cos() * r, a.sin() * r);
                painter.circle_filled(p, 0.8 + bg_hash(i * 19) * 0.8, Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), (100.0 * (1.0 - r / (base_r + 30.0))) as u8));
            }
        }

        // Gradual exposure flash.
        if granted {
            let flash = (1.0 - phase).powf(4.0) * 12.0;
            painter.rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), flash as u8));
        } else if failed {
            let flash = (1.0 - elapsed / 2.4).max(0.0).powf(5.0) * 22.0;
            painter.rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(255, 30, 20, flash as u8));
        }
        // Corner ticks.
        for i in 0..9 {
            let x = rect.left() + rect.width() * i as f32 / 8.0;
            painter.line_segment([egui::pos2(x, rect.top()), egui::pos2(x, rect.top() + 6.0)], Stroke::new(0.8, side_dim));
            painter.line_segment([egui::pos2(x, rect.bottom() - 6.0), egui::pos2(x, rect.bottom())], Stroke::new(0.8, side_dim));
        }
        // Vignette.
        for i in 0..18 {
            let inset = i as f32 * 11.0;
            let alpha = (3.0 + i as f32 * 0.55) as u8;
            painter.rect_stroke(rect.shrink(inset), 0.0, Stroke::new(13.0, Color32::from_rgba_unmultiplied(0, 2, 4, alpha)), egui::StrokeKind::Inside);
        }
    }

    fn request_overlay(&mut self, ctx: &egui::Context) {
        if !self.show_request { return; }
        self.mission_backdrop(ctx);
        let screen = ctx.screen_rect();
        let open = ctx.animate_bool_with_time(egui::Id::new("cz_request_composer_open"), true, 0.24);
        let now = ctx.input(|input| input.time);
        egui::Area::new(egui::Id::new("cz_request_composer"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                ui.allocate_ui_with_layout(screen.size(), Layout::top_down(Align::Center), |ui| {
                    ui.painter().rect_filled(screen, 0.0, Color32::from_rgba_unmultiplied(2, 5, 7, (42.0 * open) as u8));
                    ui.add_space(16.0 + (1.0 - open) * 20.0);
                    let panel = egui::Frame::none()
                        .fill(PANEL_DEEP)
                        .stroke(Stroke::new(1.0, accent_dim()))
                        .show(ui, |ui| {
                            ui.set_width(640.0);
                            let header = egui::Frame::none()
                                .fill(Color32::from_rgba_unmultiplied(7, 14, 17, 235))
                                .inner_margin(egui::Margin::symmetric(18, 13))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        cz_med_cross(ui, cyan());
                                        ui.add_space(4.0);
                                        ui.vertical(|ui| {
                                            ui.label(RichText::new("发布医疗求援").font(cz_mono(15.0)).color(INK).strong());
                                            ui.label(RichText::new("DISTRESS REQUEST / PRIORITY CHANNEL").font(cz_mono(12.0)).color(FAINT));
                                        });
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            if ui.add(egui::Button::new(RichText::new("×").font(cz_mono(17.0)).color(MUTED)).frame(false)).clicked() {
                                                self.show_request = false;
                                            }
                                            ui.add_space(8.0);
                                            ui.label(RichText::new("LIVE").font(cz_mono(12.0)).color(accent_dim()));
                                            ui.label(RichText::new("●").font(cz_mono(12.0)).color(accent()));
                                        });
                                    });
                                });
                            ui.painter().line_segment(
                                [egui::pos2(header.response.rect.left(), header.response.rect.bottom()), egui::pos2(header.response.rect.right(), header.response.rect.bottom())],
                                Stroke::new(1.0, LINE),
                            );
                            egui::Frame::none()
                                .inner_margin(egui::Margin::symmetric(20, 14))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new("01 / LOCATION").font(cz_mono(12.0)).color(accent_dim()));
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            ui.label(RichText::new("SECURE CHANNEL / 只读游戏日志").font(cz_mono(12.0)).color(FAINT));
                                        });
                                    });
                                    ui.add_space(8.0);
                                    ui.horizontal(|ui| {
                                        ui.vertical(|ui| {
                                            ui.label(RichText::new("星系").font(cz_mono(12.0)).color(FAINT));
                                            ui.add(egui::TextEdit::singleline(&mut self.draft.system).desired_width(190.0).font(cz_mono(12.0)));
                                        });
                                        ui.add_space(14.0);
                                        ui.vertical(|ui| {
                                            ui.label(RichText::new("精确位置").font(cz_mono(12.0)).color(FAINT));
                                            let location_response = ui.add(egui::TextEdit::singleline(&mut self.draft.location).desired_width(380.0).font(cz_mono(12.0)).hint_text("输入精确位置，例如 十字军 · 奥里森平台"));
                                            if self.request_focus_location {
                                                location_response.request_focus();
                                                self.request_focus_location = false;
                                            }
                                        });
                                    });
                                    ui.add_space(13.0);
                                    ui.label(RichText::new("危急等级 / SEVERITY").font(cz_mono(12.0)).color(FAINT));
                                    ui.add_space(5.0);
                                    ui.horizontal(|ui| {
                                        let mut next_severity: Option<String> = None;
                                        for (index, (value, label, color)) in [("critical", "危急", danger()), ("urgent", "紧急", amber()), ("standard", "常规", accent())].into_iter().enumerate() {
                                            let selected = self.draft.severity == value;
                                            let fill = if selected { Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 26) } else { Color32::from_rgba_unmultiplied(188, 216, 214, 6) };
                                            let stroke = if selected { Stroke::new(1.0, color) } else { Stroke::new(1.0, LINE) };
                                            let button = egui::Button::new(RichText::new(format!("0{}  {}", index + 1, label)).font(cz_mono(12.0)).color(if selected { color } else { MUTED }).strong()).fill(fill).stroke(stroke).min_size(egui::vec2(186.0, 34.0));
                                            if ui.add(button).clicked() { next_severity = Some(value.to_owned()); }
                                        }
                                        if let Some(value) = next_severity { self.draft.severity = value; }
                                    });
                                    ui.add_space(13.0);
                                    ui.label(RichText::new("请求标题 / SUBJECT").font(cz_mono(12.0)).color(FAINT));
                                    ui.add(egui::TextEdit::singleline(&mut self.draft.title).desired_width(f32::INFINITY).font(cz_mono(12.0)).hint_text("例：十字军 · 氧气泄漏，需要救援"));
                                    ui.add_space(11.0);
                                    ui.label(RichText::new("现场情况 / SITUATION").font(cz_mono(12.0)).color(FAINT));
                                    ui.add(egui::TextEdit::multiline(&mut self.draft.description).desired_rows(3).desired_width(f32::INFINITY).font(cz_mono(12.0)).hint_text("说明伤员人数、威胁、可用的通讯方式与安全接近路径。至少 10 字。"));
                                    ui.add_space(12.0);
                                    ui.horizontal(|ui| {
                                        ui.vertical(|ui| {
                                            ui.label(RichText::new("威胁等级").font(cz_mono(12.0)).color(FAINT));
                                            ui.add(egui::TextEdit::singleline(&mut self.draft.threat).desired_width(150.0).font(cz_mono(12.0)));
                                        });
                                        ui.add_space(16.0);
                                        ui.vertical(|ui| {
                                            ui.label(RichText::new("受困人数").font(cz_mono(12.0)).color(FAINT));
                                            ui.horizontal(|ui| {
                                                let mut crew = self.draft.crew;
                                                if cz_micro_button(ui, "−", MUTED).clicked() { crew = (crew - 1).max(1); }
                                                ui.label(RichText::new(format!("{:04}", crew)).font(cz_mono(12.0)).color(INK_SOFT));
                                                if cz_micro_button(ui, "+", MUTED).clicked() { crew = (crew + 1).min(9999); }
                                                self.draft.crew = crew;
                                                ui.label(RichText::new("最大 9999 人").font(cz_mono(12.0)).color(FAINT));
                                            });
                                        });
                                    });
                                    if let Some(error) = &self.action_error {
                                        ui.add_space(5.0);
                                        ui.label(RichText::new(format!("请求被拒绝 / {error}")).font(cz_mono(12.0)).color(SIGNAL));
                                    }
                                });
                            egui::Frame::none()
                                .fill(Color32::from_rgba_unmultiplied(6, 12, 15, 220))
                                .inner_margin(egui::Margin::symmetric(20, 12))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new(if self.action_busy { "正在广播求援信号..." } else { "提交后会立即广播至所有值班成员" }).font(cz_mono(12.0)).color(if self.action_busy { amber() } else { FAINT }));
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            let send = ui.add_enabled(!self.action_busy, egui::Button::new(RichText::new("发送求援").font(cz_mono(12.0)).color(BG_DEEP).strong()).fill(accent()).min_size(egui::vec2(180.0, 34.0)));
                                            if send.clicked() { self.submit_request(); }
                                            if ui.add(egui::Button::new(RichText::new("取消").font(cz_mono(12.0)).color(MUTED)).frame(false)).clicked() { self.show_request = false; }
                                            if self.action_busy { ui.spinner(); }
                                        });
                                    });
                                });
                        });
                    let rect = panel.response.rect;
                    let scan_y = rect.top() + ((now * 0.24).fract() as f32) * rect.height();
                    ui.painter().rect_filled(egui::Rect::from_min_max(egui::pos2(rect.left(), scan_y), egui::pos2(rect.right(), scan_y + 1.0)), 0.0, Color32::from_rgba_unmultiplied(119, 244, 212, 22));
                    let corner = 14.0;
                    let stroke = Stroke::new(1.0, accent_dim());
                    for (x, y, dx, dy) in [(rect.left(), rect.top(), 1.0, 1.0), (rect.right(), rect.top(), -1.0, 1.0), (rect.left(), rect.bottom(), 1.0, -1.0), (rect.right(), rect.bottom(), -1.0, -1.0)] {
                        ui.painter().line_segment([egui::pos2(x, y), egui::pos2(x + dx * corner, y)], stroke);
                        ui.painter().line_segment([egui::pos2(x, y), egui::pos2(x, y + dy * corner)], stroke);
                    }
                });
            });
    }

    fn brief_overlay(&mut self, ctx: &egui::Context) {
        let Some(beacon) = self.brief_target.clone() else { return };
        self.mission_backdrop(ctx);
        let text = |key: &str| beacon.get(key).and_then(|value| value.as_str()).unwrap_or("").to_owned();
        let id = text("id");
        let code = text("code");
        let title = text("title");
        let category = text("category");
        let kind = text("kind");
        let kind_label = text("kindLabel");
        let compensation = beacon.get("compensation").cloned().unwrap_or(serde_json::Value::Null);
        let pay_type = compensation.get("type").and_then(|value| value.as_str()).unwrap_or("none");
        let pay_amount = compensation.get("amount").and_then(|value| value.as_u64()).unwrap_or(0);
        let barter_terms = compensation.get("barterTerms").and_then(|value| value.as_str()).unwrap_or("");
        let slots = beacon.get("slots").cloned().unwrap_or(serde_json::Value::Null);
        let slots_max = slots.get("max").and_then(|value| value.as_u64()).unwrap_or(1);
        let slots_accepted = slots.get("accepted").and_then(|value| value.as_u64()).unwrap_or(0);
        let schedule = beacon.get("schedule").cloned().unwrap_or(serde_json::Value::Null);
        let starts_at = schedule.get("startsAt").and_then(|value| value.as_str()).unwrap_or("");
        let system = text("system");
        let location = text("location");
        let severity = text("severity");
        let threat = text("threat");
        let description = text("description");
        let status = text("status");
        let created = text("createdAt").replace('T', " ");
        let crew = beacon.get("crewSize").and_then(|value| value.as_u64()).unwrap_or(1);
        let requester = beacon.get("requester").cloned().unwrap_or(serde_json::Value::Null);
        let requester_id = requester.get("id").and_then(|value| value.as_str()).unwrap_or("");
        let counterpart = requester.get("callsign").and_then(|value| value.as_str()).unwrap_or("未知");
        let reputation = requester.get("reputation").and_then(|value| value.as_i64()).unwrap_or(0);
        let my_id = self.dashboard.as_ref().and_then(|value| value.get("user")).and_then(|value| value.get("id")).and_then(|value| value.as_str()).unwrap_or("");
        let role = self.user_role();
        let can_accept = (role == "rescuer" || role == "admin") && !my_id.is_empty() && my_id != requester_id && status == "open";
        let color = if severity == "critical" { danger() } else if severity == "urgent" { amber() } else { accent() };
        let description_short: String = if description.chars().count() > 260 {
            format!("{}…", description.chars().take(260).collect::<String>())
        } else {
            description.clone()
        };
        let mut close = false;
        let mut accept = false;
        let mut copy_location = false;
        egui::Window::new("signal_brief")
            .title_bar(false)
            .order(egui::Order::Foreground)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .frame(egui::Frame::none().fill(modal_fill()).stroke(Stroke::new(1.0, color)).inner_margin(egui::Margin::same(18)))
            .show(ctx, |ui| {
                ui.set_width(560.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(if kind == "medical" { "现场简报" } else { "行动简报" }).font(cz_mono(14.0)).color(color).strong());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button(RichText::new("×").font(cz_mono(16.0)).color(MUTED)).clicked() { close = true; }
                    });
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new(code.clone()).font(cz_mono(13.0)).color(color).strong());
                    ui.label(RichText::new(format!("{} / {} / {:02}", status_label_zh(&status), severity_label_zh(&severity), crew)).font(cz_mono(12.0)).color(FAINT));
                });
                ui.label(RichText::new(title.clone()).font(cz_display(21.0)).color(INK).strong());
                let type_line = if kind == "medical" { format!("{category} / {system}") } else { format!("{kind_label} / {category} / {system}") };
                ui.label(RichText::new(type_line).font(cz_mono(12.0)).color(MUTED));
                if kind != "medical" {
                    let pay = if pay_type == "auec" { format!("{} aUEC", pay_amount) } else if pay_type == "barter" { format!("以物易物 / {barter_terms}") } else { "无报酬".to_owned() };
                    let when = if starts_at.is_empty() { "立即".to_owned() } else { starts_at.replace('T', " ") };
                    ui.label(RichText::new(format!("队伍 {}/{} · {pay} · {when}", slots_accepted, slots_max)).font(cz_mono(12.0)).color(amber()));
                }
                ui.add_space(8.0);
                egui::Frame::none().fill(PANEL_2).stroke(Stroke::new(1.0, LINE_STRONG)).inner_margin(egui::Margin::same(10)).show(ui, |ui| {
                    ui.set_width(532.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("位置").font(cz_mono(12.0)).color(FAINT));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if cz_micro_button(ui, "复制", MUTED).clicked() { copy_location = true; }
                        });
                    });
                    ui.label(RichText::new(if location.is_empty() { "未标定".to_owned() } else { location.clone() }).font(cz_mono(13.0)).color(INK));
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("威胁").font(cz_mono(12.0)).color(FAINT));
                        ui.label(RichText::new(if threat.is_empty() { "未标注".to_owned() } else { threat.clone() }).font(cz_mono(12.0)).color(amber()));
                        ui.add_space(12.0);
                        ui.label(RichText::new("求助者").font(cz_mono(12.0)).color(FAINT));
                        ui.label(RichText::new(format!("{counterpart} / 信誉 {reputation}")).font(cz_mono(12.0)).color(accent()));
                    });
                });
                ui.add_space(8.0);
                ui.label(RichText::new("现场描述").font(cz_mono(12.0)).color(FAINT));
                ui.label(RichText::new(if description_short.is_empty() { "无补充描述。".to_owned() } else { description_short }).font(cz_mono(12.0)).color(INK_SOFT));
                ui.add_space(4.0);
                ui.label(RichText::new(format!("接收于 {created}")).font(cz_mono(12.0)).color(FAINT));
                if !can_accept {
                    ui.add_space(5.0);
                    ui.label(RichText::new(if status != "open" { "该行动已不在待响应状态。" } else if my_id == requester_id { "这是你发布的请求，不能由本机接受。" } else { "当前账号角色为只读，无法接受信标。" }).font(cz_mono(12.0)).color(MUTED));
                }
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if ui.add_enabled(can_accept && !self.action_busy, egui::Button::new(RichText::new("接受求援").font(cz_mono(13.0)).color(BG_DEEP).strong()).fill(accent()).min_size(egui::vec2(190.0, 32.0))).clicked() {
                        accept = true;
                    }
                    if self.action_busy { ui.spinner(); }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if cz_micro_button(ui, "关闭", MUTED).clicked() { close = true; }
                    });
                });
            });
        if copy_location && !location.is_empty() {
            ctx.copy_text(location.clone());
            self.push_event(EventLevel::Info, format!("简报 / 已复制 {code} 的位置"));
        }
        if accept && can_accept && !self.action_busy {
            self.accept_beacon(id.clone());
            self.brief_target = None;
        } else if close {
            self.brief_target = None;
        }
    }

    fn operations_log_overlay(&mut self, ctx: &egui::Context) {
        if !self.show_log { return; }
        self.mission_backdrop(ctx);
        let page_size = 14usize;
        let total = self.events.len();
        let pages = ((total + page_size - 1) / page_size).max(1);
        self.log_page = self.log_page.min(pages - 1);
        let start = (self.log_page * page_size) as usize;
        let page_events: Vec<UiEvent> = self.events.iter().rev().skip(start).take(page_size).cloned().collect();
        let mut close = false;
        let mut prev = false;
        let mut next = false;
        let mut copy = false;
        egui::Window::new("operations_log")
            .title_bar(false)
            .order(egui::Order::Foreground)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .frame(egui::Frame::none().fill(modal_fill()).stroke(Stroke::new(1.0, accent())).inner_margin(egui::Margin::same(18)))
            .show(ctx, |ui| {
                ui.set_width(680.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("操作日志").font(cz_mono(14.0)).color(accent()).strong());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button(RichText::new("×").font(cz_mono(16.0)).color(MUTED)).clicked() { close = true; }
                    });
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("本地事件日志 / {:02} 条", total)).font(cz_mono(12.0)).color(FAINT));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if cz_micro_button(ui, "复制全部", MUTED).clicked() { copy = true; }
                    });
                });
                ui.add_space(6.0);
                ui.painter().line_segment([egui::pos2(ui.max_rect().left(), ui.cursor().top()), egui::pos2(ui.max_rect().right(), ui.cursor().top())], Stroke::new(1.0, LINE));
                ui.add_space(5.0);
                if page_events.is_empty() {
                    ui.label(RichText::new("暂无本地事件").font(cz_mono(12.0)).color(FAINT));
                } else {
                    for event in &page_events {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(event.at.format("%H:%M:%S").to_string()).font(cz_mono(12.0)).color(FAINT));
                            ui.add_space(8.0);
                            let event_tone = match event.level { EventLevel::Info => GlowTone::Info, EventLevel::Good => GlowTone::Online, EventLevel::Warn => GlowTone::Warn, EventLevel::Signal => GlowTone::Alert };
                            backlit_chip(ui, event.level.tag(), event_tone, 12.0);
                            ui.add_space(8.0);
                            ui.add(egui::Label::new(RichText::new(&event.text).font(cz_mono(12.0)).color(INK_SOFT)).wrap());
                        });
                        ui.add_space(3.0);
                    }
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.add_enabled(self.log_page > 0, egui::Button::new(RichText::new("上一页").font(cz_mono(12.0)).color(MUTED))).clicked() { prev = true; }
                    ui.label(RichText::new(format!("第 {:02} / {:02} 页", self.log_page + 1, pages)).font(cz_mono(12.0)).color(FAINT));
                    if ui.add_enabled(self.log_page + 1 < pages, egui::Button::new(RichText::new("下一页").font(cz_mono(12.0)).color(MUTED))).clicked() { next = true; }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if cz_micro_button(ui, "关闭", MUTED).clicked() { close = true; }
                    });
                });
            });
        if copy {
            let text = self.events.iter().map(|event| format!("{} {} {}", event.at.format("%H:%M:%S"), event.level.tag(), event.text)).collect::<Vec<_>>().join("\n");
            ctx.copy_text(text);
            self.push_event(EventLevel::Info, "日志 / 已复制本地审计记录");
        }
        if prev { self.log_page = self.log_page.saturating_sub(1); }
        if next { self.log_page = (self.log_page + 1).min(pages - 1); }
        if close { self.show_log = false; }
    }

    fn mission_overlays(&mut self, ctx: &egui::Context) {
        if self.complete_target.is_some() {
            self.complete_overlay(ctx);
        } else if self.rate_target.is_some() {
            self.rate_overlay(ctx);
        } else if self.cancel_target.is_some() {
            self.cancel_overlay(ctx);
        } else if self.handover_target.is_some() {
            self.handover_overlay(ctx);
        }
    }

    fn mission_backdrop(&self, ctx: &egui::Context) {
        let screen = ctx.screen_rect();
        egui::Area::new(egui::Id::new("cz_mission_backdrop"))
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (rect, _response) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter().rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(1, 4, 6, 200));
            });
    }

    fn complete_overlay(&mut self, ctx: &egui::Context) {
        let Some(target) = self.complete_target.clone() else { return };
        self.mission_backdrop(ctx);
        let mut close = false;
        let mut submit = false;
        egui::Window::new("complete_contract")
            .title_bar(false)
            .order(egui::Order::Foreground)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .frame(egui::Frame::none().fill(modal_fill()).stroke(Stroke::new(1.0, accent())).inner_margin(egui::Margin::same(18)))
            .show(ctx, |ui| {
                ui.set_width(560.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("完成确认").font(cz_mono(14.0)).color(accent()).strong());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button(RichText::new("×").font(cz_mono(16.0)).color(MUTED)).clicked() { close = true; }
                    });
                });
                ui.label(RichText::new(format!("{} / {}", target.code, target.title)).font(cz_mono(13.0)).color(INK));
                ui.label(RichText::new(format!("求助者 → 救援员 / {}", target.counterpart)).font(cz_mono(12.0)).color(FAINT));
                ui.add_space(10.0);
                ui.label(RichText::new("救援结果").font(cz_mono(12.0)).color(MUTED));
                ui.horizontal_wrapped(|ui| {
                    for (value, label, color) in [
                        ("stabilized", "现场稳定", accent()),
                        ("evacuated", "安全撤离", accent()),
                        ("recovered", "人员回收", accent()),
                        ("partial", "部分完成", amber()),
                    ] {
                        if cz_micro_button(ui, label, if self.completion_outcome == value { color } else { FAINT }).clicked() {
                            self.completion_outcome = value.to_owned();
                        }
                    }
                });
                ui.add_space(7.0);
                ui.label(RichText::new("任务备注（可选）").font(cz_mono(12.0)).color(MUTED));
                ui.add(egui::TextEdit::multiline(&mut self.completion_note).desired_rows(3).desired_width(f32::INFINITY).font(cz_mono(12.0)).hint_text("记录交付状态、伤员处置或需要补充的现场情况。"));
                ui.label(RichText::new("确认完成后将关闭任务、结算救援积分，并进入双向评价。").font(cz_mono(12.0)).color(FAINT));
                if let Some(error) = &self.action_error {
                    ui.add_space(5.0);
                    ui.label(RichText::new(format!("拒绝 / {error}")).font(cz_mono(12.0)).color(SIGNAL));
                }
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if ui.add_enabled(!self.action_busy, egui::Button::new(RichText::new("确认完成").font(cz_mono(13.0)).color(BG_DEEP).strong()).fill(accent()).min_size(egui::vec2(230.0, 32.0))).clicked() {
                        submit = true;
                    }
                    if self.action_busy { ui.spinner(); }
                });
            });
        if close { self.complete_target = None; self.action_error = None; }
        if submit && !self.action_busy {
            self.action_error = None;
            self.complete_mission(target, self.completion_outcome.clone(), self.completion_note.clone());
        }
    }

    fn rate_overlay(&mut self, ctx: &egui::Context) {
        let Some(target) = self.rate_target.clone() else { return };
        self.mission_backdrop(ctx);
        let (positive, negative) = if target.role == MissionRole::Requester {
            (
                &["响应迅速", "处置专业", "沟通清晰", "搜索精准", "沉着可靠", "守约完成"][..],
                &["响应失约", "处置不当", "沟通恶劣", "擅自撤离", "虚假完成"][..],
            )
        } else {
            (
                &["沟通清晰", "信息准确", "守约配合", "冷静可靠"][..],
                &["恶意蹲守", "虚假求救", "言语辱骂", "中途失联", "滥用信标"][..],
            )
        };
        let mut close = false;
        let mut submit = false;
        egui::Window::new("rate_contract")
            .title_bar(false)
            .order(egui::Order::Foreground)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .frame(egui::Frame::none().fill(modal_fill()).stroke(Stroke::new(1.0, accent())).inner_margin(egui::Margin::same(18)))
            .show(ctx, |ui| {
                ui.set_width(560.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("双向评价").font(cz_mono(14.0)).color(accent()).strong());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button(RichText::new("×").font(cz_mono(16.0)).color(MUTED)).clicked() { close = true; }
                    });
                });
                ui.label(RichText::new(format!("{} / {}", target.code, target.title)).font(cz_mono(13.0)).color(INK));
                ui.label(RichText::new(format!("评价对象 / {}", target.counterpart)).font(cz_mono(12.0)).color(FAINT));
                ui.add_space(9.0);
                ui.label(RichText::new("星级").font(cz_mono(12.0)).color(MUTED));
                ui.horizontal(|ui| {
                    for score in 1..=5 {
                        let color = if self.rating_score == score { accent() } else { FAINT };
                        if cz_micro_button(ui, &format!("{score} ★"), color).clicked() {
                            self.rating_score = score;
                        }
                    }
                });
                ui.add_space(6.0);
                ui.label(RichText::new("标签").font(cz_mono(12.0)).color(MUTED));
                ui.horizontal_wrapped(|ui| {
                    for tag in positive.iter().chain(negative.iter()) {
                        let selected = self.rating_tags.iter().any(|value| value == tag);
                        if cz_micro_button(ui, tag, if selected { accent() } else { FAINT }).clicked() {
                            if selected {
                                self.rating_tags.retain(|value| value != tag);
                            } else if self.rating_tags.len() < 4 {
                                self.rating_tags.push((*tag).to_owned());
                            }
                        }
                    }
                });
                ui.add_space(6.0);
                ui.label(RichText::new("评价说明").font(cz_mono(12.0)).color(MUTED));
                ui.add(egui::TextEdit::multiline(&mut self.rating_comment).desired_rows(3).desired_width(f32::INFINITY).font(cz_mono(12.0)).hint_text("描述真实体验。1–2 星必须选择负面标签并至少填写 10 个字符。"));
                if let Some(error) = &self.action_error {
                    ui.add_space(5.0);
                    ui.label(RichText::new(format!("拒绝 / {error}")).font(cz_mono(12.0)).color(SIGNAL));
                }
                ui.add_space(12.0);
                if ui.add_enabled(!self.action_busy, egui::Button::new(RichText::new("提交评价").font(cz_mono(13.0)).color(BG_DEEP).strong()).fill(accent()).min_size(egui::vec2(230.0, 32.0))).clicked() {
                    submit = true;
                }
            });
        if close { self.rate_target = None; self.action_error = None; }
        if submit && !self.action_busy {
            let negative_selected = self.rating_tags.iter().any(|tag| negative.contains(&tag.as_str()));
            if self.rating_score <= 2 && (self.rating_comment.trim().chars().count() < 10 || !negative_selected) {
                self.action_error = Some("1–2 星必须选择一个负面标签，并填写不少于 10 个字符的具体说明。".to_owned());
            } else {
                self.action_error = None;
                self.rate_mission(target, self.rating_score, self.rating_comment.clone(), self.rating_tags.clone());
            }
        }
    }

    fn cancel_overlay(&mut self, ctx: &egui::Context) {
        let Some(target) = self.cancel_target.clone() else { return };
        self.mission_backdrop(ctx);
        let mut close = false;
        let mut submit = false;
        egui::Window::new("cancel_contract")
            .title_bar(false)
            .order(egui::Order::Foreground)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .frame(egui::Frame::none().fill(modal_fill()).stroke(Stroke::new(1.0, amber())).inner_margin(egui::Margin::same(18)))
            .show(ctx, |ui| {
                ui.set_width(460.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("关闭信标").font(cz_mono(14.0)).color(amber()).strong());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button(RichText::new("×").font(cz_mono(16.0)).color(MUTED)).clicked() { close = true; }
                    });
                });
                ui.label(RichText::new(format!("{} / {}", target.code, target.title)).font(cz_mono(13.0)).color(INK));
                ui.label(RichText::new("信标尚未被接受。关闭后不会再向救援员广播。").font(cz_mono(12.0)).color(MUTED));
                ui.add_space(8.0);
                ui.label(RichText::new("原因（可选）").font(cz_mono(12.0)).color(MUTED));
                ui.add(egui::TextEdit::singleline(&mut self.cancel_reason).desired_width(f32::INFINITY).font(cz_mono(12.0)).hint_text("例如：已自行脱险 / 误触信标"));
                if let Some(error) = &self.action_error {
                    ui.add_space(5.0);
                    ui.label(RichText::new(format!("拒绝 / {error}")).font(cz_mono(12.0)).color(SIGNAL));
                }
                ui.add_space(12.0);
                if ui.add_enabled(!self.action_busy, egui::Button::new(RichText::new("确认关闭").font(cz_mono(13.0)).color(BG_DEEP).strong()).fill(amber()).min_size(egui::vec2(210.0, 32.0))).clicked() {
                    submit = true;
                }
            });
        if close { self.cancel_target = None; self.action_error = None; }
        if submit && !self.action_busy {
            self.action_error = None;
            let reason = self.cancel_reason.clone();
            self.cancel_mission(target, reason);
        }
    }

    fn handover_overlay(&mut self, ctx: &egui::Context) {
        let Some(target) = self.handover_target.clone() else { return };
        self.mission_backdrop(ctx);
        let mut close = false;
        let mut submit = false;
        egui::Window::new("handover_contract")
            .title_bar(false)
            .order(egui::Order::Foreground)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .frame(egui::Frame::none().fill(modal_fill()).stroke(Stroke::new(1.0, amber())).inner_margin(egui::Margin::same(18)))
            .show(ctx, |ui| {
                ui.set_width(480.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("例外交接").font(cz_mono(14.0)).color(amber()).strong());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button(RichText::new("×").font(cz_mono(16.0)).color(MUTED)).clicked() { close = true; }
                    });
                });
                ui.label(RichText::new(format!("{} / {}", target.code, target.title)).font(cz_mono(13.0)).color(INK));
                ui.label(RichText::new("交接待调度台批准，批准前你仍对本次任务负责。").font(cz_mono(12.0)).color(MUTED));
                ui.add_space(8.0);
                ui.label(RichText::new("交接原因（至少 12 字符）").font(cz_mono(12.0)).color(MUTED));
                ui.add(egui::TextEdit::multiline(&mut self.handover_reason).desired_rows(3).desired_width(f32::INFINITY).font(cz_mono(12.0)).hint_text("说明为什么无法继续执行，以及建议的交接方式。"));
                if let Some(error) = &self.action_error {
                    ui.add_space(5.0);
                    ui.label(RichText::new(format!("拒绝 / {error}")).font(cz_mono(12.0)).color(SIGNAL));
                }
                ui.add_space(12.0);
                if ui.add_enabled(!self.action_busy, egui::Button::new(RichText::new("提交交接申请").font(cz_mono(13.0)).color(BG_DEEP).strong()).fill(amber()).min_size(egui::vec2(230.0, 32.0))).clicked() {
                    submit = true;
                }
            });
        if close { self.handover_target = None; self.action_error = None; }
        if submit && !self.action_busy {
            if self.handover_reason.trim().chars().count() < 12 {
                self.action_error = Some("交接原因至少 12 个字符。".to_owned());
            } else {
                self.action_error = None;
                self.handover_mission(target, self.handover_reason.clone());
            }
        }
    }

    fn notice_overlay(&mut self, ctx: &egui::Context) {
        self.notices.retain(|notice| notice.started.elapsed() < Duration::from_secs(8));
        let Some(notice) = self.notices.last() else { return };
        let screen = ctx.screen_rect();
        let t = notice.started.elapsed().as_secs_f32();
        let slide = (1.0 - (t / 0.35).min(1.0)) * 70.0;
        let width = (screen.width() - 40.0).min(470.0);
        let pos = egui::pos2(screen.right() - width - 18.0 + slide, screen.top() + 92.0);
        let color = notice.color;
        let title_zh = notice.title_zh.clone();
        let title_en = notice.title_en.clone();
        let title_ja = notice.title_ja.clone();
        let title_ko = notice.title_ko.clone();
        let body = notice.body.clone();
        let mut close = false;
        egui::Area::new(egui::Id::new("cz_notice"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos)
            .show(ctx, |ui| {
                let frame = egui::Frame::none()
                    .fill(Color32::from_rgba_unmultiplied(5, 12, 14, 224))
                    .stroke(Stroke::new(1.0, color))
                    .inner_margin(egui::Margin::same(13));
                let frame_response = frame.show(ui, |ui| {
                    ui.set_width(width - 28.0);
                    let rect = ui.max_rect();
                    cz_corners(ui.painter(), rect, color);
                    cz_hazard(ui.painter(), Rect::from_min_max(rect.min, egui::pos2(rect.right(), rect.top() + 2.0)));
                    ui.horizontal(|ui| {
                        cz_med_cross(ui, color);
                        ui.label(RichText::new(&title_zh).font(cz_mono(15.0)).color(color).strong());
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.button(RichText::new("×").font(cz_mono(15.0)).color(MUTED)).clicked() {
                                close = true;
                            }
                        });
                    });
                    ui.add_space(3.0);
                    ui.label(RichText::new(body).font(cz_mono(12.0)).color(INK_SOFT));
                    ui.add_space(3.0);
                    ui.label(RichText::new("本机终端已同步").font(cz_mono(12.0)).color(FAINT));
                });
                let glow_rect = frame_response.response.rect;
                for layer in 1..5 {
                    let expand = layer as f32 * 5.0;
                    ui.painter().rect_stroke(glow_rect.expand(expand), 0.0, Stroke::new(1.0, Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 28_u8.saturating_sub(layer as u8 * 5))), egui::StrokeKind::Outside);
                }
            });
        if close {
            self.notices.pop();
        }
    }

    fn title_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("cz_title_bar")
            .exact_height(36.0)
            .frame(egui::Frame::none().fill(BG_DEEP))
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                let painter = ui.painter();
                painter.line_segment(
                    [egui::pos2(rect.left(), rect.bottom()), egui::pos2(rect.right(), rect.bottom())],
                    Stroke::new(1.0, LINE_STRONG),
                );
                painter.rect_filled(
                    Rect::from_min_max(egui::pos2(rect.left(), rect.bottom() - 2.0), rect.max),
                    0.0,
                    Color32::from_rgb(18, 27, 32),
                );
                ui.horizontal(|ui| {
                    ui.add_space(10.0);
                    if let Some(texture) = &self.brand_texture {
                        ui.add(egui::Image::new((texture.id(), egui::vec2(20.0, 20.0))));
                    } else {
                        cz_lamp(ui, accent(), 4.0);
                    }
                    ui.add_space(8.0);
                    ui.label(RichText::new("CODE ").font(cz_mono(13.0)).color(INK).strong());
                    ui.label(RichText::new("ZERO").font(cz_mono(13.0)).color(accent()).strong());
                    ui.label(RichText::new("// 现场终端").font(cz_mono(12.0)).color(MUTED));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_space(5.0);
                        if cz_window_button(ui, 2).clicked() {
                            ctx.send_viewport_cmd(ViewportCommand::Close);
                        }
                        if cz_window_button(ui, 1).clicked() {
                            self.maximized = !self.maximized;
                            ctx.send_viewport_cmd(ViewportCommand::Maximized(self.maximized));
                        }
                        if cz_window_button(ui, 0).clicked() {
                            ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
                        }
                        if cz_window_button(ui, 3).clicked() {
                            self.toggle_fullscreen(ctx);
                        }
                        ui.add_space(10.0);
                        ui.label(
                            RichText::new(format!("字号 {}%", self.font_percent()))
                                .font(cz_mono(12.0))
                                .color(FAINT),
                        );
                        ui.add_space(6.0);
                        ui.label(RichText::new("终端 CZ-07").font(cz_mono(12.0)).color(MUTED));
                    });
                });
                let drag_rect = Rect::from_min_max(
                    egui::pos2(rect.left() + 4.0, rect.top() + 1.0),
                    egui::pos2(rect.right() - 198.0, rect.bottom() - 1.0),
                );
                let drag = ui.interact(drag_rect, ui.id().with("cz_title_drag"), Sense::click_and_drag());
                if drag.drag_started() {
                    ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                }
                if drag.double_clicked() {
                    self.maximized = !self.maximized;
                    ctx.send_viewport_cmd(ViewportCommand::Maximized(self.maximized));
                }
            });
    }

    fn status_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("cz_status_bar")
            .exact_height(32.0)
            .frame(egui::Frame::none().fill(BG_DEEP))
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                ui.painter().line_segment(
                    [egui::pos2(rect.left(), rect.bottom()), egui::pos2(rect.right(), rect.bottom())],
                    Stroke::new(1.0, LINE_STRONG),
                );
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add_space(10.0);
                    ui.label(RichText::new("CZ://").font(cz_mono(12.0)).color(accent_dim()));
                    ui.add_space(6.0);
                    backlit_chip(ui, self.phase.zh(), phase_tone(self.phase), 12.0);
                    ui.add_space(9.0);
                    ui.label(RichText::new("日志").font(cz_mono(12.0)).color(FAINT));
                    ui.label(
                        RichText::new(if self.log_status.starts_with("在线") { "在线" } else { "等待" })
                            .font(cz_mono(12.0))
                            .color(if self.log_status.starts_with("在线") { accent() } else { amber() }),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_space(10.0);
                        ui.label(RichText::new(Local::now().format("%H:%M:%S").to_string()).font(cz_mono(12.0)).color(MUTED));
                        ui.add_space(12.0);
                        ui.label(
                            RichText::new(if self.sse_connected { "链路 / 实时" } else { "链路 / 降级" })
                                .font(cz_mono(12.0))
                                .color(if self.sse_connected { accent() } else { amber() }),
                        );
                        ui.add_space(10.0);
                        if flat_button(ui, if self.sound_enabled { "音效 开" } else { "音效 关" }, if self.sound_enabled { MUTED } else { FAINT }).clicked() {
                            self.toggle_sound();
                        }
                        ui.add_space(10.0);
                        ui.label(RichText::new("操作员").font(cz_mono(12.0)).color(FAINT));
                        ui.label(RichText::new(self.user_name()).font(cz_mono(12.0)).color(INK_SOFT));
                    });
                });
            });
    }


    fn left_rail(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("cz_left_rail")
            .exact_width(self.rail_width(ctx, 224.0))
            .resizable(false)
            .frame(egui::Frame::none().fill(rail_fill()).stroke(Stroke::new(1.0, LINE)).inner_margin(egui::Margin::symmetric(8, 0)))
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing = egui::vec2(5.0, 2.0);
                let compact = ui.available_height() < 650.0 || font_scale() > 1.2;
                ui.add_space(7.0);
                cz_section(ui, "01", "操作员", "身份");
                ui.add_space(2.0);
                cz_data(ui, "玩家", self.player.clone().unwrap_or_else(|| "扫描中".to_owned()), accent());
                cz_data(ui, "RSI", self.player.clone().unwrap_or_else(|| "—".to_owned()), INK_SOFT);
                if let Some(geid) = self.player_geid.clone().filter(|value| !value.is_empty()) {
                    cz_data_copy(ui, "游戏 ID", &geid, MUTED);
                } else {
                    cz_data(ui, "游戏 ID", "—", MUTED);
                }
                let mode = if self.linked && !self.api.token.is_empty() { ("在线 / 手动", accent()) } else { ("本地 / 离线", amber()) };
                cz_data(ui, "模式", mode.0.to_owned(), mode.1);
                ui.add_space(7.0);
                cz_section(ui, "02", "游戏链路", "只读");
                ui.add_space(2.0);
                cz_data(ui, "来源", self.log_source_label(), amber());
                cz_data_chip(ui, "日志", &self.log_status, if self.log_status.starts_with("在线") { GlowTone::Online } else { GlowTone::Warn });
                if font_scale() <= 1.2 {
                    let path = shorten_path(&self.config.log_path);
                    ui.add(egui::Label::new(RichText::new(path).font(cz_mono(12.0)).color(FAINT)).truncate());
                }
                let response = ui.add(
                    egui::TextEdit::singleline(&mut self.path_edit)
                        .desired_width(f32::INFINITY)
                        .font(cz_mono(12.0)),
                );
                if response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    self.set_path(self.path_edit.clone());
                }
                ui.horizontal(|ui| {
                    if cz_micro_button(ui, "检测", accent()).clicked() {
                        let detected = detect_log_path();
                        self.set_path(detected);
                    }
                    if cz_micro_button(ui, "重连", amber()).clicked() {
                        self.reconnect();
                    }
                });
                ui.add_space(7.0);
                cz_section(ui, "03", "快捷键", "全局");
                ui.add_space(2.0);
                cz_hotkey(ui, &self.hotkeys.down_label, "倒地", danger());
                cz_hotkey(ui, &self.hotkeys.safe_label, "恢复", accent());
                cz_hotkey(ui, &self.hotkeys.suppress_label, "抑制", amber());
                if let Some(error) = &self.hotkeys.error {
                    ui.label(RichText::new(error).font(cz_mono(12.0)).color(SIGNAL));
                }
                if !compact {
                    let dock = ui.available_height() - 112.0;
                    if dock > 0.0 { ui.add_space(dock); }
                    cz_section(ui, "04", "设备", "配对");
                    ui.add_space(2.0);
                    cz_data(ui, "账号", self.user_name(), accent());
                    cz_data(ui, "设备", "已连接 / 令牌", accent());
                    cz_data(ui, "接口", "cz.cltbbs.com", MUTED);
                    ui.add_space(2.0);
                    if flat_button(ui, "[ 打开网站 ]", accent()).clicked() {
                        open_url(SITE_URL);
                    }
                }
                ui.add_space(7.0);
            });
    }


    fn right_rail(&mut self, ctx: &egui::Context) {
        egui::SidePanel::right("cz_right_rail")
            .exact_width(self.rail_width(ctx, 246.0))
            .resizable(false)
            .frame(egui::Frame::none().fill(rail_fill()).inner_margin(egui::Margin::symmetric(8, 0)))
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing = egui::vec2(5.0, 2.0);
                ui.set_max_width((ui.available_width() - 16.0).max(120.0));
                ui.add_space(7.0);
                cz_section(ui, "05", "实时求援", "中继");
                let open = self.dashboard.as_ref()
                    .and_then(|value| value.get("openBeacons"))
                    .and_then(|value| value.as_array())
                    .cloned()
                    .unwrap_or_default();
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    let count_tone = if open.is_empty() { GlowTone::Neutral } else if open.iter().any(|beacon| beacon.get("severity").and_then(|value| value.as_str()) == Some("critical")) { GlowTone::Alert } else if open.iter().any(|beacon| beacon.get("severity").and_then(|value| value.as_str()) == Some("urgent")) { GlowTone::Warn } else { GlowTone::Info };
                    backlit_chip(ui, &format!("{:02} / 待响应", open.len()), count_tone, 12.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_space(8.0);
                        if flat_button(ui, "+", accent()).on_hover_text("发布求援").clicked() {
                            self.action_error = None;
                            self.show_request = true;
                        }
                    });
                });
                if open.is_empty() {
                    ui.add_space(2.0);
                    ui.label(RichText::new("暂无求援 / 全域静默").font(cz_mono(12.0)).color(FAINT));
                } else {
                    for beacon in open.iter().take(3) {
                        let id = beacon.get("id").and_then(|value| value.as_str()).unwrap_or("").to_owned();
                        let code = beacon.get("code").and_then(|value| value.as_str()).unwrap_or("SIGNAL");
                        let title = beacon.get("title").and_then(|value| value.as_str()).unwrap_or("医疗请求");
                        let location = beacon.get("location").and_then(|value| value.as_str()).unwrap_or("未标定");
                        let severity = beacon.get("severity").and_then(|value| value.as_str()).unwrap_or("urgent");
                        let kind = beacon.get("kind").and_then(|value| value.as_str()).unwrap_or("medical");
                        let kind_label = beacon.get("kindLabel").and_then(|value| value.as_str()).unwrap_or("医疗救援");
                        let color = if severity == "critical" { danger() } else if severity == "urgent" { amber() } else { accent() };
                        let role = self.user_role();
                        let my_id = self.dashboard.as_ref().and_then(|value| value.get("user")).and_then(|value| value.get("id")).and_then(|value| value.as_str()).unwrap_or("");
                        let requester_id = beacon.get("requester").and_then(|value| value.get("id")).and_then(|value| value.as_str()).unwrap_or("");
                        let is_own = !my_id.is_empty() && my_id == requester_id;
                        let can_accept = (role == "rescuer" || role == "admin") && !is_own;
                        let mut accept = false;
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(code).font(cz_mono(12.0)).color(color).strong());
                            ui.label(RichText::new(severity_label_zh(severity)).font(cz_mono(12.0)).color(FAINT));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.add_space(8.0);
                                if can_accept {
                                    if flat_button(ui, "+", accent()).on_hover_text("接受该求援").clicked() {
                                        accept = true;
                                    }
                                } else if is_own {
                                    ui.label(RichText::new("我的").font(cz_mono(12.0)).color(amber()));
                                } else {
                                    ui.label(RichText::new("RO").font(cz_mono(12.0)).color(FAINT));
                                }
                            });
                        });
                        if accept {
                            self.accept_beacon(id.clone());
                        }
                        let brief_text = if kind == "medical" { format!("{title} / {location}") } else { format!("{kind_label} · {title} / {location}") };
                        let brief = ui.add(egui::Label::new(RichText::new(brief_text).font(cz_mono(12.0)).color(MUTED)).truncate().sense(Sense::click())).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("打开行动简报");
                        if brief.clicked() {
                            self.brief_target = Some(beacon.clone());
                        }
                        ui.add_space(1.0);
                    }
                }
                if let Some(own) = self.dashboard.as_ref().and_then(|value| value.get("myRequest")).filter(|value| !value.is_null()) {
                    let code = own.get("code").and_then(|value| value.as_str()).unwrap_or("求援");
                    let status = own.get("status").and_then(|value| value.as_str()).unwrap_or("open");
                    ui.label(RichText::new(format!("我的 / {code} / {}", status_label_zh(status))).font(cz_mono(12.0)).color(amber()));
                } else if let Some(mission) = self.dashboard.as_ref().and_then(|value| value.get("myMission")).filter(|value| !value.is_null()) {
                    let code = mission.get("code").and_then(|value| value.as_str()).unwrap_or("任务");
                    ui.label(RichText::new(format!("进行中 / {code} / 响应中")).font(cz_mono(12.0)).color(accent()));
                }
                if let Some(uec) = self.uec_index.clone() {
                    cz_section(ui, "06", "UEC 指数", "购买力");
                    ui.add_space(2.0);
                    let index = uec.get("index").and_then(|row| row.as_f64()).unwrap_or(0.0);
                    let change = uec.get("change").and_then(|row| row.as_f64()).unwrap_or(0.0);
                    let pct = uec.get("changePct").and_then(|row| row.as_f64()).unwrap_or(0.0);
                    let since = uec.get("sinceBasePct").and_then(|row| row.as_f64()).unwrap_or(index - 100.0);
                    let tone = if change < 0.0 { danger() } else { accent() };
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("{:.2}", index)).font(cz_display(26.0)).color(INK).strong());
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(RichText::new(format!("{:+.2} / {:+.2}%", change, pct)).font(cz_mono(12.0)).color(tone));
                        });
                    });
                    ui.label(RichText::new(format!("自 2023-12 基准 100 / {:+.2}%", since)).font(cz_mono(11.0)).color(FAINT));
                    ui.add_space(2.0);
                }
                let dock = ui.available_height() - 104.0;
                if dock > 0.0 { ui.add_space(dock); }
                cz_section(ui, "07", "设置", "本地");
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    if flat_button(ui, "[-]", MUTED).clicked() {
                        self.adjust_font_scale(-0.05, ctx);
                    }
                    ui.label(RichText::new(format!("{}%", self.font_percent())).font(cz_mono(12.0)).color(accent()));
                    if flat_button(ui, "[+]", accent()).clicked() {
                        self.adjust_font_scale(0.05, ctx);
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new("开机自启").font(cz_mono(12.0)).color(FAINT));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_space(8.0);
                        let (label, color) = if self.config.auto_start { ("开", accent()) } else { ("关", FAINT) };
                        if flat_button(ui, label, color).clicked() {
                            self.toggle_autostart();
                        }
                    });
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new("终端设置").font(cz_mono(12.0)).color(FAINT));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_space(8.0);
                        if flat_button(ui, "打开设置 ›", accent()).clicked() { self.show_settings = true; }
                    });
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new("视觉系统").font(cz_mono(12.0)).color(FAINT));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_space(8.0);
                        if flat_button(ui, &format!("{} ›", self.theme.short()), accent()).on_hover_text("打开主题选择器 / F10").clicked() {
                            self.show_themes = true;
                        }
                    });
                });
                ui.add_space(7.0);
            });
    }


    fn main_console(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(console_fill()).inner_margin(egui::Margin::symmetric(10, 0)))
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing = egui::vec2(6.0, 2.0);
                ui.add_space(7.0);
                let header_top = ui.cursor().top();
                let header_rect = ui.max_rect();
                let painter = ui.painter();
                painter.text(egui::pos2(header_rect.left(), header_top), Align2::LEFT_TOP, "[ 现场终端 ]", cz_mono(12.0), accent());
                painter.text(egui::pos2(header_rect.left() + 158.0, header_top), Align2::LEFT_TOP, "// 救援链路", cz_mono(12.0), FAINT);
                if font_scale() <= 1.2 {
                    painter.text(egui::pos2(header_rect.right(), header_top), Align2::RIGHT_TOP, "节点 07 / 本地", cz_mono(12.0), FAINT);
                }
                let line_y = header_top + 17.0;
                painter.line_segment(
                    [egui::pos2(header_rect.left(), line_y), egui::pos2(header_rect.right(), line_y)],
                    Stroke::new(1.0, LINE),
                );
                ui.add_space(21.0);
                self.phase_console(ui);
                self.mission_bar(ui);
                self.event_stream(ui);
                if ui.ctx().screen_rect().height() >= 720.0 {
                    let dock = ui.available_height() - 116.0;
                    if dock > 0.0 { ui.add_space(dock); }
                    self.diagnostics_panel(ui);
                }
                let bottom = ui.max_rect().bottom();
                let prompt_y = bottom - 3.0;
                ui.painter().line_segment(
                    [egui::pos2(ui.max_rect().left(), prompt_y - 17.0), egui::pos2(ui.max_rect().right(), prompt_y - 17.0)],
                    Stroke::new(1.0, LINE),
                );
                ui.painter().text(
                    egui::pos2(ui.max_rect().left() + 2.0, prompt_y),
                    Align2::LEFT_BOTTOM,
                    r"A:\CZ\AUDIT> _",
                    cz_mono(12.0),
                    FAINT,
                );
                ui.allocate_space(egui::vec2(ui.available_width(), ui.available_height().max(0.0)));
            });
    }


    fn mission_bar(&mut self, ui: &mut egui::Ui) {
        let Some(data) = self.dashboard.clone() else { return };
        let my_id = data.get("user").and_then(|value| value.get("id")).and_then(|value| value.as_str()).unwrap_or("");
        let text = |beacon: &serde_json::Value, key: &str| beacon.get(key).and_then(|value| value.as_str()).unwrap_or("").to_owned();
        let has_rating = |beacon: &serde_json::Value, key: &str| beacon.get(key).map(|value| !value.is_null()).unwrap_or(false);
        let target_for = |beacon: &serde_json::Value, role: MissionRole, action: MissionAction| {
            let counterpart = match role {
                MissionRole::Requester => beacon.get("responder").and_then(|value| value.get("callsign")).and_then(|value| value.as_str()).unwrap_or("未指派").to_owned(),
                MissionRole::Responder => beacon.get("requester").and_then(|value| value.get("callsign")).and_then(|value| value.as_str()).unwrap_or("未知").to_owned(),
            };
            (MissionTarget {
                id: text(beacon, "id"),
                code: text(beacon, "code"),
                title: text(beacon, "title"),
                counterpart,
                role,
            }, action)
        };
        let mut selected: Option<(MissionTarget, MissionAction)> = None;
        if let Some(request) = data.get("myRequest").filter(|value| !value.is_null()) {
            if text(request, "status") == "accepted" {
                selected = Some(target_for(request, MissionRole::Requester, MissionAction::Complete));
            }
        }
        if selected.is_none() {
            if let Some(open) = data.get("myBeacons").and_then(|value| value.as_array()).and_then(|rows| rows.iter().rev().find(|row| text(row, "status") == "open")) {
                selected = Some(target_for(open, MissionRole::Requester, MissionAction::Cancel));
            }
        }
        if selected.is_none() {
            if let Some(done) = data.get("myBeacons").and_then(|value| value.as_array()).and_then(|rows| rows.iter().rev().find(|row| text(row, "status") == "completed" && !has_rating(row, "rating"))) {
                selected = Some(target_for(done, MissionRole::Requester, MissionAction::Rate));
            }
        }
        if selected.is_none() {
            if let Some(mission) = data.get("myMission").filter(|value| !value.is_null()) {
                if text(mission, "status") == "accepted" {
                    selected = Some(target_for(mission, MissionRole::Responder, MissionAction::Handover));
                }
            }
        }
        if selected.is_none() {
            if let Some(done) = data.get("myRescues").and_then(|value| value.as_array()).and_then(|rows| rows.iter().rev().find(|row| text(row, "status") == "completed" && !has_rating(row, "requesterReview"))) {
                selected = Some(target_for(done, MissionRole::Responder, MissionAction::Rate));
            }
        }
        let Some((target, action)) = selected else { return };
        let color = match action {
            MissionAction::Complete | MissionAction::Rate => accent(),
            MissionAction::Cancel | MissionAction::Handover => amber(),
        };
        let (verb, side) = match action {
            MissionAction::Complete => ("完成确认", "求助者"),
            MissionAction::Cancel => ("关闭信标", "求助者"),
            MissionAction::Rate => ("提交评价", if target.role == MissionRole::Requester { "评价救援员" } else { "评价求助者" }),
            MissionAction::Handover => ("例外交接", "响应者"),
        };
        let mut clicked = false;
        ui.add_space(3.0);
        let top = ui.cursor().top();
        ui.painter().line_segment(
            [egui::pos2(ui.max_rect().left(), top), egui::pos2(ui.max_rect().right(), top)],
            Stroke::new(1.0, LINE),
        );
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("任务").font(cz_mono(12.0)).color(color));
            ui.add_space(5.0);
            ui.add(egui::Label::new(RichText::new(format!("{} / {}", target.code, target.title)).font(cz_mono(12.0)).color(INK)).truncate());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if cz_micro_button(ui, &format!("[ {} ]", verb), color).clicked() && !self.action_busy {
                    clicked = true;
                }
                ui.add_space(8.0);
                ui.label(RichText::new(format!("{} / {}", side, target.counterpart)).font(cz_mono(12.0)).color(FAINT));
            });
        });
        if clicked {
            self.action_error = None;
            match action {
                MissionAction::Complete => {
                    self.completion_outcome = "stabilized".to_owned();
                    self.completion_note.clear();
                    self.complete_target = Some(target);
                }
                MissionAction::Cancel => {
                    self.cancel_reason.clear();
                    self.cancel_target = Some(target);
                }
                MissionAction::Rate => {
                    self.rating_score = 5;
                    self.rating_comment.clear();
                    self.rating_tags.clear();
                    self.rate_target = Some(target);
                }
                MissionAction::Handover => {
                    self.handover_reason.clear();
                    self.handover_target = Some(target);
                }
            }
        }
    }

    fn phase_console(&mut self, ui: &mut egui::Ui) {
        let compact = ui.available_height() < 580.0 || font_scale() > 1.2;
        ui.horizontal(|ui| {
            ui.label(RichText::new("系统状态 / 状态机").font(cz_mono(12.0)).color(cyan()));
            ui.add_space(7.0);
            ui.label(RichText::new("医疗 // 现场单元 07").font(cz_mono(12.0)).color(FAINT));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new("自动发布：锁定").font(cz_mono(12.0)).color(FAINT));
                ui.add_space(8.0);
                cz_lamp(ui, self.phase.color(), 4.0);
            });
        });
        ui.add_space(4.0);
        backlit_chip(ui, self.phase.zh(), phase_tone(self.phase), 25.0);
        ui.add_space(2.0);
        if !compact {
            ui.label(RichText::new(match self.phase {
                Phase::Standby => "等待游戏日志接入。链路确认后由人工决定下一步。",
                Phase::Linked => "日志在线。若你已倒地，按确认键打开发布台。",
                Phase::Downed => "已确认倒地。发布台已打开；填写位置后发送，或按抑制键退出。",
                Phase::Safe => "已恢复。未接受的求援会自动关闭；已接单求援需联系调度台。",
                Phase::Suppressed => "主动重生。正在自动中止本机求援，不计信誉扣分。",
                Phase::Dead => "检测到本机死亡事件。正在自动中止本机求援。",
            }).font(cz_mono(12.0)).color(MUTED));
        }
        ui.add_space(4.0);
        let time = ui.input(|i| i.time);
        let ecg_color = match self.phase { Phase::Downed => danger(), Phase::Suppressed | Phase::Dead => amber(), _ => cyan() };
        paint_ecg(ui, if compact { 32.0 } else { 38.0 }, ecg_color, time);
        ui.add_space(4.0);
        let mut action = 0u8;
        let tile_width = (ui.available_width() - 8.0) / 3.0;
        ui.horizontal(|ui| {
            if cz_action_tile(ui, tile_width, "D", "倒地", "本地确认", danger()).clicked() {
                action = 1;
            }
            ui.add_space(2.0);
            if cz_action_tile(ui, tile_width, "R", "恢复", "已恢复", accent()).clicked() {
                action = 2;
            }
            ui.add_space(2.0);
            if cz_action_tile(ui, tile_width, "X", "抑制", "抑制发布", amber()).clicked() {
                action = 3;
            }
        });
        if action == 1 {
            let ctx = ui.ctx().clone();
            self.action_down(&ctx);
        } else if action == 2 {
            let ctx = ui.ctx().clone();
            self.action_safe(&ctx);
        } else if action == 3 {
            let ctx = ui.ctx().clone();
            self.action_suppress(&ctx);
        }
        ui.add_space(5.0);
    }


    fn event_stream(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("本地事件日志").font(cz_mono(12.0)).color(accent_dim()));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if flat_button(ui, "[ 完整日志 ]", MUTED).clicked() {
                    self.show_log = true;
                    self.log_page = 0;
                }
                ui.add_space(8.0);
                ui.label(RichText::new("实时审计 / 本地").font(cz_mono(12.0)).color(FAINT));
            });
        });
        let line_y = ui.cursor().top() + 2.0;
        ui.painter().line_segment(
            [egui::pos2(ui.max_rect().left(), line_y), egui::pos2(ui.max_rect().right(), line_y)],
            Stroke::new(1.0, LINE),
        );
        ui.add_space(5.0);
        let limit = if ui.ctx().screen_rect().height() < 640.0 || font_scale() > 1.2 { 3 } else { 8 };
        for event in self.events.iter().rev().take(limit) {
            ui.horizontal(|ui| {
                ui.label(RichText::new(event.at.format("%H:%M:%S").to_string()).font(cz_mono(12.0)).color(FAINT));
                ui.add_space(6.0);
                let event_tone = match event.level { EventLevel::Info => GlowTone::Info, EventLevel::Good => GlowTone::Online, EventLevel::Warn => GlowTone::Warn, EventLevel::Signal => GlowTone::Alert };
                backlit_chip(ui, event.level.tag(), event_tone, 12.0);
                ui.add_space(6.0);
                ui.add(egui::Label::new(RichText::new(&event.text).font(cz_mono(12.0)).color(INK_SOFT)).truncate());
            });
            ui.add_space(1.0);
        }
        let left = ui.max_rect().left();
        let right = ui.max_rect().right();
        let bottom = ui.max_rect().bottom() - 24.0;
        let mut tick = ui.cursor().top() + 8.0;
        while tick < bottom {
            ui.painter().line_segment([egui::pos2(left, tick), egui::pos2(left + 3.0, tick)], Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 10)));
            ui.painter().line_segment([egui::pos2(right - 3.0, tick), egui::pos2(right, tick)], Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 10)));
            tick += 28.0;
        }
    }

    fn diagnostics_panel(&mut self, ui: &mut egui::Ui) {
        cz_section(ui, "08", "链路诊断", "本地");
        ui.add_space(2.0);
        let width = (ui.available_width() - 26.0) / 2.0;
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.set_width(width);
                let token_ok = !self.api.token.is_empty();
                diag_row(ui, "令牌", if token_ok { "已认证 / 摘要有效" } else { "未接入" }, if token_ok { GlowTone::Online } else { GlowTone::Alert });
                diag_row(ui, "中继", if self.sse_connected { "实时 / 已连接" } else { "轮询 / 降级" }, if self.sse_connected { GlowTone::Online } else { GlowTone::Warn });
                diag_row(ui, "日志", &self.log_status, if self.log_status.starts_with("在线") { GlowTone::Online } else { GlowTone::Warn });
            });
            ui.add_space(14.0);
            ui.vertical(|ui| {
                ui.set_width(width);
                let hotkey_ok = self.hotkeys.error.is_none();
                diag_row(ui, "快捷键", if hotkey_ok { "全局 / 已注册" } else { "冲突 / 备用键" }, if hotkey_ok { GlowTone::Online } else { GlowTone::Warn });
                diag_row(ui, "自动发布", "锁定 / 人工确认", GlowTone::Neutral);
                diag_row(ui, "版本", &format!("v{} / WIN64", env!("CARGO_PKG_VERSION")), GlowTone::Info);
            });
        });
        ui.add_space(2.0);
    }

    fn footer_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("cz_footer")
            .exact_height(21.0)
            .frame(egui::Frame::none().fill(BG_DEEP))
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                ui.painter().line_segment(
                    [egui::pos2(rect.left(), rect.top()), egui::pos2(rect.right(), rect.top())],
                    Stroke::new(1.0, LINE),
                );
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add_space(10.0);
                    ui.label(RichText::new("就绪").font(cz_mono(12.0)).color(accent()));
                    ui.add_space(8.0);
                    ui.label(RichText::new("本地审计 / 只读").font(cz_mono(12.0)).color(FAINT));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_space(10.0);
                        ui.label(RichText::new("频道 08 / 本地").font(cz_mono(12.0)).color(FAINT));
                        ui.add_space(12.0);
                        ui.label(RichText::new("链路 / 本地").font(cz_mono(12.0)).color(MUTED));
                    });
                });
            });
    }


    fn log_source_label(&self) -> String {
        if self.config.log_path.contains("PTU") {
            "测试服 / 游戏日志".to_owned()
        } else if self.config.log_path.contains("LIVE") {
            "正式服 / 游戏日志".to_owned()
        } else {
            "自定义 / 游戏日志".to_owned()
        }
    }
}

fn severity_label_zh(value: &str) -> &'static str {
    match value {
        "critical" => "危急",
        "urgent" => "紧急",
        "standard" => "常规",
        _ => "未知",
    }
}

fn status_label_zh(value: &str) -> &'static str {
    match value {
        "open" => "待响应",
        "accepted" => "进行中",
        "completed" => "已完成",
        "cancelled" => "已关闭",
        _ => "未知",
    }
}

fn dos_rule(ui: &mut egui::Ui, color: Color32) {
    let width = ui.available_width().max(40.0);
    let (response, _painter) = ui.allocate_painter(egui::vec2(width, 10.0), Sense::hover());
    let rect = response.rect;
    let y = rect.center().y;
    ui.painter().line_segment(
        [egui::pos2(rect.left() + 7.0, y), egui::pos2(rect.right() - 7.0, y)],
        Stroke::new(1.0, color),
    );
    ui.painter().text(rect.left_center(), Align2::LEFT_CENTER, "+", cz_mono(14.0), color);
    ui.painter().text(rect.right_center(), Align2::RIGHT_CENTER, "+", cz_mono(14.0), color);
}

fn parse_version(value: &str) -> Option<(u32, u32, u32)> {
    let mut parts = value.trim().trim_start_matches('v').split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next().unwrap_or("0").parse().ok()?;
    Some((major, minor, patch))
}

fn normalize_sha(value: &str) -> String {
    value.trim().trim_start_matches("sha256:").to_ascii_lowercase()
}

fn cleanup_update_artifacts() {
    let current = std::env::current_exe().ok();
    let mut dirs = vec![
        std::env::temp_dir().join("CodeZeroCompanion-update"),
        std::env::temp_dir().join("CodeZeroCompanion-update-fallback"),
        std::env::temp_dir().join("CodeZeroCompanion-update-exe"),
        config_dir().join("updates"),
    ];
    if let Some(parent) = current.as_ref().and_then(|path| path.parent()) {
        dirs.push(parent.join(".codezero-update"));
        if let Ok(entries) = fs::read_dir(parent) {
            for entry in entries.flatten() {
                let path = entry.path();
                let name = path.file_name().and_then(|value| value.to_str()).unwrap_or("");
                if name.ends_with(".old") || name == "update-error.log" || name == "CodeZeroCompanion-updater.exe" {
                    let _ = fs::remove_file(path);
                }
            }
        }
    }
    for dir in &dirs {
        if dir.exists() {
            let _ = fs::remove_dir_all(dir);
        }
    }
    // The updater helper can still hold its own file open when the new app
    // starts. Retry once it has definitely exited so no updater copies remain.
    let retry_dirs = dirs.clone();
    let retry_parent = current.as_ref().and_then(|path| path.parent()).map(|path| path.to_path_buf());
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(4));
        for dir in retry_dirs {
            if dir.exists() { let _ = fs::remove_dir_all(dir); }
        }
        if let Some(parent) = retry_parent {
            if let Ok(entries) = fs::read_dir(parent) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    let name = path.file_name().and_then(|value| value.to_str()).unwrap_or("");
                    if name.ends_with(".old") || name == "update-error.log" || name == "CodeZeroCompanion-updater.exe" {
                        let _ = fs::remove_file(path);
                    }
                }
            }
        }
    });
}

fn prepare_update_dir() -> Result<PathBuf, String> {
    let candidates = [
        std::env::temp_dir().join("CodeZeroCompanion-update"),
        config_dir().join("updates"),
        std::env::temp_dir().join("CodeZeroCompanion-update-fallback"),
        std::env::current_exe().ok().and_then(|path| path.parent().map(|parent| parent.join(".codezero-update"))).unwrap_or_else(|| std::env::temp_dir().join("CodeZeroCompanion-update-exe")),
    ];
    let mut last_error = String::from("没有可用的更新目录。");
    for dir in candidates {
        match fs::create_dir_all(&dir) {
            Ok(()) => {
                let probe = dir.join(".write-probe");
                match fs::write(&probe, b"ok") {
                    Ok(()) => {
                        let _ = fs::remove_file(&probe);
                        return Ok(dir);
                    }
                    Err(error) => last_error = format!("无法写入更新目录：{error}"),
                }
            }
            Err(error) => last_error = format!("无法创建更新目录：{error}"),
        }
    }
    Err(last_error)
}

fn format_size(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

fn spinner(ui: &egui::Ui) -> &'static str {
    let time = ui.input(|input| input.time) as usize;
    ["|", "/", "-", "\\"][time / 4 % 4]
}

fn update_progress_bar(ui: &mut egui::Ui, fraction: f32, label: &str) {
    let width = ui.available_width();
    let (rect, _response) = ui.allocate_exact_size(egui::vec2(width, 24.0), Sense::hover());
    let fraction = fraction.clamp(0.0, 1.0);
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, Color32::from_rgb(3, 3, 4));
    painter.rect_stroke(rect, 0.0, Stroke::new(1.0, LINE_STRONG), egui::StrokeKind::Inside);
    let fill = Rect::from_min_max(rect.min, egui::pos2(rect.left() + rect.width() * fraction, rect.bottom()));
    painter.rect_filled(fill.shrink(2.0), 0.0, Color32::from_rgba_unmultiplied(accent().r(), accent().g(), accent().b(), 42));
    let scan = rect.left() + rect.width() * ((ui.input(|input| input.time) as f32 * 0.28).fract());
    painter.line_segment([egui::pos2(scan, rect.top() + 2.0), egui::pos2(scan, rect.bottom() - 2.0)], Stroke::new(1.0, Color32::from_rgba_unmultiplied(accent().r(), accent().g(), accent().b(), 90)));
    painter.text(rect.left_center() + egui::vec2(10.0, 0.0), Align2::LEFT_CENTER, label, cz_mono(12.0), INK_SOFT);
    painter.text(rect.right_center() - egui::vec2(10.0, 0.0), Align2::RIGHT_CENTER, format!("{:>3}%", (fraction * 100.0).round() as i32), cz_mono(12.0), accent());
}

fn update_scan(ui: &mut egui::Ui, progress: f32) {
    let width = ui.available_width().max(80.0);
    let (rect, _response) = ui.allocate_exact_size(egui::vec2(width, 8.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(255, 255, 255, 5));
    let x = rect.left() + rect.width() * progress.clamp(0.0, 1.0);
    painter.line_segment([egui::pos2(rect.left(), rect.center().y), egui::pos2(x, rect.center().y)], Stroke::new(1.0, accent_dim()));
}

fn dos_action_button(ui: &mut egui::Ui, label: &str, enabled: bool) -> egui::Response {
    let size = egui::vec2(126.0, 30.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let accent = if enabled { accent() } else { FAINT };
    let hovered = enabled && response.hovered();
    let painter = ui.painter();
    painter.rect_filled(
        rect,
        0.0,
        if hovered { Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 18) } else { Color32::from_rgb(7, 7, 8) },
    );
    painter.rect_stroke(rect, 0.0, Stroke::new(1.0, if enabled { accent_dim() } else { LINE }), egui::StrokeKind::Inside);
    painter.rect_filled(Rect::from_min_size(rect.min, egui::vec2(2.0, rect.height())), 0.0, accent);
    painter.text(rect.center(), Align2::CENTER_CENTER, label, cz_mono(13.0), if enabled { accent } else { FAINT });
    if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}

fn cz_mono(size: f32) -> FontId { FontId::new(size * font_scale(), FontFamily::Monospace) }
fn cz_display(size: f32) -> FontId { FontId::new(size * font_scale(), FontFamily::Proportional) }


fn cz_med_cross(ui: &mut egui::Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), Sense::hover());
    let painter = ui.painter();
    let c = rect.center();
    painter.line_segment([egui::pos2(c.x - 4.0, c.y), egui::pos2(c.x + 4.0, c.y)], Stroke::new(1.5, color));
    painter.line_segment([egui::pos2(c.x, c.y - 4.0), egui::pos2(c.x, c.y + 4.0)], Stroke::new(1.5, color));
}

fn cz_lamp(ui: &mut egui::Ui, color: Color32, radius: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(radius * 2.0 + 2.0, radius * 2.0 + 2.0), Sense::hover());
    let painter = ui.painter();
    painter.circle_filled(rect.center(), radius + 1.0, color.gamma_multiply(0.18));
    painter.circle_filled(rect.center(), radius, color);
}

fn cz_corners(painter: &egui::Painter, rect: Rect, color: Color32) {
    let l = 10.0;
    let pts = [
        (egui::pos2(rect.left(), rect.top() + l), egui::pos2(rect.left(), rect.top())),
        (egui::pos2(rect.left(), rect.top()), egui::pos2(rect.left() + l, rect.top())),
        (egui::pos2(rect.right() - l, rect.top()), egui::pos2(rect.right(), rect.top())),
        (egui::pos2(rect.right(), rect.top()), egui::pos2(rect.right(), rect.top() + l)),
        (egui::pos2(rect.left(), rect.bottom() - l), egui::pos2(rect.left(), rect.bottom())),
        (egui::pos2(rect.left(), rect.bottom()), egui::pos2(rect.left() + l, rect.bottom())),
        (egui::pos2(rect.right() - l, rect.bottom()), egui::pos2(rect.right(), rect.bottom())),
        (egui::pos2(rect.right(), rect.bottom() - l), egui::pos2(rect.right(), rect.bottom())),
    ];
    for (a, b) in pts {
        painter.line_segment([a, b], Stroke::new(1.0, color));
    }
}

fn cz_hazard(painter: &egui::Painter, rect: Rect) {
    if is_minimal() {
        painter.rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(210, 210, 210, 26));
        return;
    }
    let mut x = rect.left();
    let mut index = 0;
    while x < rect.right() {
        if index % 2 == 0 {
            painter.rect_filled(
                Rect::from_min_max(egui::pos2(x, rect.top()), egui::pos2((x + 7.0).min(rect.right()), rect.bottom())),
                0.0,
                hazard(),
            );
        }
        x += 7.0;
        index += 1;
    }
}

fn cz_panel(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    let (fill, margin) = if is_minimal() {
        (Color32::from_rgba_unmultiplied(12, 12, 13, 232), 7)
    } else {
        (Color32::from_rgba_unmultiplied(9, 15, 19, 205), 8)
    };
    egui::Frame::none()
        .fill(fill)
        .stroke(Stroke::new(1.0, LINE_STRONG))
        .inner_margin(egui::Margin::same(margin))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
}

fn cz_section(ui: &mut egui::Ui, index: &str, title: &str, sub: &str) {
    let response = ui.horizontal(|ui| {
        ui.add_space(2.0);
        ui.label(RichText::new(index).font(cz_mono(12.0)).color(accent_dim()));
        ui.add_space(2.0);
        ui.label(RichText::new(title).font(cz_mono(12.0)).color(INK_SOFT).strong());
        if font_scale() <= 1.2 {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(2.0);
                ui.label(RichText::new(sub).font(cz_mono(12.0)).color(FAINT));
            });
        }
    });
    let rect = response.response.rect;
    ui.painter().line_segment(
        [egui::pos2(rect.left() + 2.0, rect.bottom() + 2.0), egui::pos2(rect.right() - 2.0, rect.bottom() + 2.0)],
        Stroke::new(1.0, LINE),
    );
    ui.add_space(1.0);
}

fn cz_data(ui: &mut egui::Ui, label: &str, value: impl Into<String>, color: Color32) {
    let value = value.into();
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).font(cz_mono(12.0)).color(FAINT));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add(egui::Label::new(RichText::new(value).font(cz_mono(12.0)).color(color)).truncate());
        });
    });
}

fn cz_data_copy(ui: &mut egui::Ui, label: &str, value: &str, color: Color32) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).font(cz_mono(12.0)).color(FAINT));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if cz_micro_button(ui, "复制", accent_dim()).clicked() {
                ui.ctx().copy_text(value.to_owned());
            }
            ui.add(egui::Label::new(RichText::new(value).font(cz_mono(12.0)).color(color)).selectable(true));
        });
    });
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum GlowTone {
    Neutral,
    Online,
    Info,
    Warn,
    Alert,
}

impl GlowTone {
    fn color(self) -> Color32 {
        match self {
            GlowTone::Neutral => Color32::from_rgb(158, 158, 160),
            GlowTone::Online => Color32::from_rgb(82, 242, 185),
            GlowTone::Info => Color32::from_rgb(117, 207, 237),
            GlowTone::Warn => Color32::from_rgb(255, 193, 92),
            GlowTone::Alert => Color32::from_rgb(255, 86, 72),
        }
    }

    fn period(self) -> f32 {
        match self {
            GlowTone::Neutral => 3.2,
            GlowTone::Online => 1.6,
            GlowTone::Info => 2.1,
            GlowTone::Warn => 1.05,
            GlowTone::Alert => 0.62,
        }
    }

    fn seed(self) -> f32 {
        match self {
            GlowTone::Neutral => 0.4,
            GlowTone::Online => 1.7,
            GlowTone::Info => 3.1,
            GlowTone::Warn => 2.4,
            GlowTone::Alert => 0.9,
        }
    }
}

fn phase_tone(phase: Phase) -> GlowTone {
    match phase {
        Phase::Standby => GlowTone::Neutral,
        Phase::Linked => GlowTone::Online,
        Phase::Downed => GlowTone::Alert,
        Phase::Safe => GlowTone::Online,
        Phase::Suppressed => GlowTone::Warn,
        Phase::Dead => GlowTone::Alert,
    }
}

fn backlit_chip(ui: &mut egui::Ui, text: &str, tone: GlowTone, size: f32) -> egui::Response {
    let color = tone.color();
    let font = cz_mono(size);
    let galley = ui.fonts(|fonts| fonts.layout_no_wrap(text.to_owned(), font.clone(), color));
    let pad = egui::vec2(6.0, 1.0);
    let desired = galley.size() + pad * 2.0;
    let (rect, response) = ui.allocate_exact_size(desired, Sense::hover());
    let time = ui.input(|input| input.time) as f32;
    let pulse = ((time / tone.period() + tone.seed()) * std::f32::consts::TAU).sin() * 0.5 + 0.5;
    let painter = ui.painter();
    painter.rect_filled(
        rect,
        0.0,
        Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), (5.0 + pulse * 9.0) as u8),
    );
    painter.rect_stroke(
        rect,
        0.0,
        Stroke::new(1.0, Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), (62.0 + pulse * 92.0) as u8)),
        egui::StrokeKind::Inside,
    );
    painter.rect_filled(
        Rect::from_min_max(rect.min, egui::pos2(rect.left() + 2.0, rect.bottom())),
        0.0,
        Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), (130.0 + pulse * 90.0) as u8),
    );
    let scan_x = rect.left() + ((time * 25.0 + tone.seed() * 17.0) % (rect.width() + 18.0)) - 9.0;
    let band = Rect::from_min_max(
        egui::pos2(scan_x.max(rect.left() + 3.0), rect.top() + 1.0),
        egui::pos2((scan_x + 9.0).min(rect.right() - 1.0), rect.bottom() - 1.0),
    );
    painter.rect_filled(band, 0.0, Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), (7.0 + pulse * 10.0) as u8));
    let text_pos = rect.center() - galley.size() / 2.0 + egui::vec2(1.0, 0.0);
    painter.galley(text_pos, galley, color);
    response
}



fn cz_data_chip(ui: &mut egui::Ui, label: &str, value: &str, tone: GlowTone) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).font(cz_mono(12.0)).color(FAINT));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            backlit_chip(ui, value, tone, 12.0);
        });
    });
}

fn diag_row(ui: &mut egui::Ui, label: &str, value: &str, tone: GlowTone) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).font(cz_mono(12.0)).color(FAINT));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(value).font(cz_mono(12.0)).color(tone.color()));
        });
    });
    ui.add_space(1.0);
}

fn cz_chip(ui: &mut egui::Ui, label: &str, value: String, color: Color32) {
    egui::Frame::none()
        .fill(PANEL_2)
        .stroke(Stroke::new(1.0, LINE_STRONG))
        .inner_margin(egui::Margin::symmetric(5, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(format!("{} {}", label, value)).font(cz_mono(12.0)).color(color));
        });
}

fn cz_micro_button(ui: &mut egui::Ui, label: &str, color: Color32) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).font(cz_mono(12.0)).color(color))
            .fill(Color32::TRANSPARENT)
            .stroke(Stroke::new(1.0, LINE))
            .min_size(egui::vec2(0.0, 19.0)),
    )
}

fn flat_button(ui: &mut egui::Ui, label: &str, color: Color32) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).font(cz_mono(12.0)).color(color))
            .frame(false)
            .min_size(egui::vec2(0.0, 18.0)),
    )
}

fn cz_hotkey(ui: &mut egui::Ui, keys: &str, action: &str, color: Color32) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(keys).font(cz_mono(12.0)).color(color));
        ui.add_space(6.0);
        ui.label(RichText::new(action).font(cz_mono(12.0)).color(MUTED));
    });
    ui.add_space(1.0);
}

fn cz_step(ui: &mut egui::Ui, number: &str, title: &str, sub: &str, done: bool, active: bool, color: Color32) {
    let accent = if active { color } else if done { accent_dim() } else { FAINT };
    ui.horizontal(|ui| {
        ui.label(RichText::new(if done { "✓" } else { number }).font(cz_mono(12.0)).color(accent));
        ui.add_space(4.0);
        ui.vertical(|ui| {
            ui.label(RichText::new(title).font(cz_mono(12.0)).color(if active { color } else { INK_SOFT }));
            ui.label(RichText::new(sub).font(cz_mono(12.0)).color(FAINT));
        });
    });
}

fn cz_action_tile(ui: &mut egui::Ui, width: f32, tag: &str, title: &str, sub: &str, color: Color32) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width.max(72.0), 43.0), Sense::click());
    let painter = ui.painter();
    if response.hovered() {
        painter.rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(255, 255, 255, 5));
    }
    painter.rect_stroke(rect, 0.0, Stroke::new(1.0, if response.hovered() { color } else { LINE }), egui::StrokeKind::Inside);
    painter.rect_filled(Rect::from_min_size(rect.min, egui::vec2(2.0, rect.height())), 0.0, color);
    painter.text(egui::pos2(rect.left() + 8.0, rect.top() + 14.0), Align2::LEFT_CENTER, format!("[{}] {}", tag, title), cz_mono(12.0), color);
    painter.text(egui::pos2(rect.left() + 8.0, rect.top() + 29.0), Align2::LEFT_CENTER, sub, cz_mono(12.0), FAINT);
    response
}

fn theme_card(ui: &mut egui::Ui, kind: ThemeKind, selected: bool) -> egui::Response {
    let palette = palette_for(kind);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(204.0, 94.0), Sense::click());
    let painter = ui.painter();
    let hover = response.hovered();
    painter.rect_filled(rect, 0.0, palette.bg);
    painter.rect_filled(Rect::from_min_max(rect.min, egui::pos2(rect.right(), rect.top() + 27.0)), 0.0, palette.panel);
    let border = if selected { palette.accent } else if hover { palette.accent_dim } else { palette.line };
    painter.rect_stroke(rect, 0.0, Stroke::new(if selected { 1.5 } else { 1.0 }, border), egui::StrokeKind::Inside);
    // Three depth bands become a tiny preview of the theme's atmosphere.
    for band in 0..3 {
        let y = rect.top() + 7.0 + band as f32 * 4.0;
        let alpha = [110u8, 55, 28][band];
        painter.line_segment(
            [egui::pos2(rect.left() + 9.0, y), egui::pos2(rect.right() - 9.0, y)],
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(palette.accent.r(), palette.accent.g(), palette.accent.b(), alpha)),
        );
    }
    painter.circle_filled(egui::pos2(rect.right() - 18.0, rect.top() + 13.0), 6.0, Color32::from_rgba_unmultiplied(palette.accent.r(), palette.accent.g(), palette.accent.b(), 52));
    painter.circle_stroke(egui::pos2(rect.right() - 18.0, rect.top() + 13.0), 10.0, Stroke::new(0.7, palette.accent_dim));
    painter.text(egui::pos2(rect.left() + 10.0, rect.top() + 41.0), Align2::LEFT_CENTER, kind.label(), cz_display(16.0), palette.ink);
    painter.text(egui::pos2(rect.left() + 10.0, rect.top() + 61.0), Align2::LEFT_CENTER, kind.feature(), cz_mono(12.0), palette.accent);
    painter.text(egui::pos2(rect.left() + 10.0, rect.top() + 78.0), Align2::LEFT_CENTER, kind.description(), cz_mono(12.0), palette.muted);
    if selected {
        painter.circle_filled(egui::pos2(rect.left() + 12.0, rect.top() + 13.0), 2.5, palette.accent);
    }
    response
}

fn cz_window_button(ui: &mut egui::Ui, kind: u8) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(29.0, 23.0), Sense::click());
    let painter = ui.painter();
    if response.hovered() {
        painter.rect_filled(rect, 0.0, if kind == 2 { danger().gamma_multiply(0.22) } else { PANEL_2 });
    }
    let stroke = Stroke::new(1.2, if kind == 2 && response.hovered() { danger_bright() } else { MUTED });
    let c = rect.center();
    match kind {
        0 => {
            painter.line_segment([egui::pos2(c.x - 5.0, c.y + 3.0), egui::pos2(c.x + 5.0, c.y + 3.0)], stroke);
        }
        1 => {
            painter.rect_stroke(Rect::from_center_size(c, egui::vec2(10.0, 9.0)), 0.0, stroke, egui::StrokeKind::Inside);
        }
        2 => {
            painter.line_segment([egui::pos2(c.x - 4.5, c.y - 4.5), egui::pos2(c.x + 4.5, c.y + 4.5)], stroke);
            painter.line_segment([egui::pos2(c.x + 4.5, c.y - 4.5), egui::pos2(c.x - 4.5, c.y + 4.5)], stroke);
        }
        _ => {
            painter.line_segment([egui::pos2(c.x - 4.5, c.y - 4.5), egui::pos2(c.x - 1.5, c.y - 4.5)], stroke);
            painter.line_segment([egui::pos2(c.x - 4.5, c.y - 4.5), egui::pos2(c.x - 4.5, c.y - 1.5)], stroke);
            painter.line_segment([egui::pos2(c.x + 4.5, c.y - 4.5), egui::pos2(c.x + 1.5, c.y - 4.5)], stroke);
            painter.line_segment([egui::pos2(c.x + 4.5, c.y - 4.5), egui::pos2(c.x + 4.5, c.y - 1.5)], stroke);
            painter.line_segment([egui::pos2(c.x - 4.5, c.y + 4.5), egui::pos2(c.x - 1.5, c.y + 4.5)], stroke);
            painter.line_segment([egui::pos2(c.x - 4.5, c.y + 4.5), egui::pos2(c.x - 4.5, c.y + 1.5)], stroke);
            painter.line_segment([egui::pos2(c.x + 4.5, c.y + 4.5), egui::pos2(c.x + 1.5, c.y + 4.5)], stroke);
            painter.line_segment([egui::pos2(c.x + 4.5, c.y + 4.5), egui::pos2(c.x + 4.5, c.y + 1.5)], stroke);
        }
    }
    response
}


fn paint_crt_overlay(ctx: &egui::Context) {
    let screen = ctx.screen_rect();
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("cz_crt_overlay")));
    let time = ctx.input(|input| input.time) as f32;
    if is_minimal() {
        let sweep = screen.top() + ((time * 9.0) % (screen.height() + 120.0)) - 60.0;
        painter.line_segment([egui::pos2(screen.left(), sweep), egui::pos2(screen.right(), sweep)], Stroke::new(1.0, Color32::from_rgba_unmultiplied(235, 235, 235, 7)));
        return;
    }

    // Fine scanlines over the whole instrument, including panels. Keep them
    // extremely dark so they read as glass, not as stripes.
    let mut y = screen.top();
    let mut row = 0u32;
    while y < screen.bottom() {
        let alpha = if row % 2 == 0 { 4 } else { 2 };
        painter.line_segment([egui::pos2(screen.left(), y), egui::pos2(screen.right(), y)], Stroke::new(0.5, Color32::from_rgba_unmultiplied(0, 0, 0, alpha)));
        y += 6.0;
        row += 1;
    }

    // A slow, almost invisible horizontal scan band.
    let scan_y = screen.top() + ((time * 11.0) % (screen.height() + 220.0)) - 110.0;
    for i in 0..7 {
        let alpha = if i < 3 { 1 + i as u8 } else { (7 - i) as u8 };
        painter.line_segment([
            egui::pos2(screen.left(), scan_y + i as f32 * 2.0),
            egui::pos2(screen.right(), scan_y + i as f32 * 2.0),
        ], Stroke::new(0.8, bg_alpha(active_palette().cyan, alpha)));
    }

    // Glass-projected dust and orbital paths. These sit above the panels at
    // very low alpha, so the tactical surface still feels alive without
    // competing with the text.
    for i in 0..26u32 {
        let x = screen.left() + bg_hash(i * 37 + 11) * screen.width();
        let base_y = screen.top() + bg_hash(i * 61 + 23) * screen.height();
        let drift = (time * (0.5 + bg_hash(i * 13) * 0.8) + i as f32).sin() * 9.0;
        let y = base_y + drift;
        let twinkle = ((time * (0.8 + bg_hash(i * 9) * 0.9) + i as f32 * 1.3).sin() * 0.5 + 0.5).powf(3.0);
        if twinkle > 0.25 {
            painter.circle_filled(egui::pos2(x, y), 0.6 + bg_hash(i * 7) * 0.5, bg_alpha(active_palette().cyan, (4.0 + twinkle * 12.0) as u8));
        }
    }
    for orbit in 0..2 {
        let mut pts = Vec::with_capacity(70);
        for i in 0..=64 {
            let t = i as f32 / 64.0;
            let x = screen.left() - screen.width() * 0.05 + screen.width() * 1.10 * t;
            let y = screen.top() + screen.height() * (0.18 + orbit as f32 * 0.12) + screen.height() * 0.46 * t * t;
            pts.push(egui::pos2(x, y));
        }
        painter.add(egui::Shape::line(pts, Stroke::new(0.6, bg_alpha(active_palette().accent, 3))));
    }

    // Edge vignette and a faint chromatic registration edge.
    for i in 0..22 {
        let inset = i as f32 * 9.0;
        let alpha = (1.0 + i as f32 * 0.32) as u8;
        painter.rect_stroke(screen.shrink(inset), 0.0, Stroke::new(11.0, Color32::from_rgba_unmultiplied(0, 2, 4, alpha)), egui::StrokeKind::Inside);
    }
    painter.line_segment([egui::pos2(screen.left(), screen.top()), egui::pos2(screen.left(), screen.bottom())], Stroke::new(1.0, bg_alpha(active_palette().accent, 10)));
    painter.line_segment([egui::pos2(screen.right() - 1.0, screen.top()), egui::pos2(screen.right() - 1.0, screen.bottom())], Stroke::new(1.0, bg_alpha(active_palette().amber, 7)));

    // Sparse sensor noise. Static positions, flicker only in alpha.
    for i in 0..36u32 {
        let x = screen.left() + bg_hash(i * 41 + 3) * screen.width();
        let g_y = screen.top() + bg_hash(i * 73 + 19) * screen.height();
        let flicker = ((time * (2.0 + bg_hash(i * 11) * 4.0) + i as f32).sin() * 0.5 + 0.5).powf(5.0);
        if flicker < 0.20 { continue; }
        painter.rect_filled(Rect::from_min_size(egui::pos2(x, g_y), Vec2::splat(1.0)), 0.0, Color32::from_rgba_unmultiplied(185, 225, 218, (2.0 + flicker * 5.0) as u8));
    }
}

fn paint_window_frame(ctx: &egui::Context) {
    let rect = ctx.screen_rect();
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("cz_window_frame")));
    painter.rect_stroke(rect.shrink(0.5), 0.0, Stroke::new(1.0, LINE_STRONG), egui::StrokeKind::Inside);
    cz_corners(&painter, rect.shrink(1.0), accent_dim());
    cz_hazard(&painter, Rect::from_min_max(rect.min, egui::pos2(rect.right(), rect.top() + 2.0)));
    for i in 1..8 {
        let x = rect.left() + rect.width() * i as f32 / 8.0;
        painter.line_segment([egui::pos2(x, rect.top()), egui::pos2(x, rect.top() + 4.0)], Stroke::new(1.0, accent_dim()));
        painter.line_segment([egui::pos2(x, rect.bottom() - 4.0), egui::pos2(x, rect.bottom())], Stroke::new(1.0, accent_dim()));
    }
}


impl eframe::App for CompanionApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_log(ctx);
        self.poll_hotkeys(ctx);
        self.poll_auth();
        self.poll_dashboard();
        self.poll_ticker();
        self.poll_uec();
        self.ensure_avatar(ctx);
        self.poll_social();
        self.poll_actions();
        self.poll_tray(ctx);
        self.poll_fullscreen_transition(ctx);
        self.poll_sse();
        self.poll_update(ctx);
        self.enforce_min_window(ctx);
        self.spawn_poll();
        self.spawn_social_poll();
        self.spawn_ticker_poll();
        self.spawn_uec_poll();
        if ctx.input(|input| input.key_pressed(egui::Key::F11)) {
            self.toggle_fullscreen(ctx);
        }
        if ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
            if self.show_settings { self.show_settings = false; save_config(&self.config); }
            else if self.alert.is_some() { self.alert = None; }
            else if self.show_request { self.show_request = false; }
            else if self.brief_target.is_some() { self.brief_target = None; }
            else if self.complete_target.is_some() { self.complete_target = None; self.action_error = None; }
            else if self.rate_target.is_some() { self.rate_target = None; self.action_error = None; }
            else if self.cancel_target.is_some() { self.cancel_target = None; self.action_error = None; }
            else if self.handover_target.is_some() { self.handover_target = None; self.action_error = None; }
            else if self.show_log { self.show_log = false; }
            else if self.show_themes { self.show_themes = false; }
            else if self.fullscreen { self.toggle_fullscreen(ctx); }
        }
        let overlay_open = self.show_themes || self.show_settings || self.alert.is_some() || self.show_request || self.brief_target.is_some() || self.complete_target.is_some() || self.rate_target.is_some() || self.cancel_target.is_some() || self.handover_target.is_some() || self.show_log;
        if !overlay_open && ctx.input(|input| (input.modifiers.command || input.modifiers.ctrl) && input.key_pressed(egui::Key::N)) {
            self.show_request = true;
            self.action_error = None;
        }
        if ctx.input(|input| input.key_pressed(egui::Key::F10)) {
            self.show_themes = !self.show_themes;
        }
        if ctx.input(|input| input.key_pressed(egui::Key::F9)) {
            self.show_settings = !self.show_settings;
            if !self.show_settings { save_config(&self.config); }
        }
        if !overlay_open && ctx.input(|input| (input.modifiers.command || input.modifiers.ctrl) && input.key_pressed(egui::Key::L)) {
            self.show_log = true;
            self.log_page = 0;
        }
        let (zoom_in, zoom_out, zoom_reset) = ctx.input(|input| (
            (input.modifiers.command || input.modifiers.ctrl) && (input.key_pressed(egui::Key::Plus) || input.key_pressed(egui::Key::Equals)),
            (input.modifiers.command || input.modifiers.ctrl) && input.key_pressed(egui::Key::Minus),
            (input.modifiers.command || input.modifiers.ctrl) && input.key_pressed(egui::Key::Num0),
        ));
        if zoom_in {
            self.adjust_font_scale(0.05, ctx);
        }
        if zoom_out {
            self.adjust_font_scale(-0.05, ctx);
        }
        if zoom_reset {
            self.font_scale = 1.0;
            self.config.font_scale = 1.0;
            set_global_font_scale(1.0);
            install_style(ctx);
            save_config(&self.config);
        }
        if self.auth_phase == AuthPhase::Granted && !self.linked {
            if self.entrance_started.map(|started| started.elapsed() >= Duration::from_millis(2100)).unwrap_or(true) {
                self.linked = true;
            }
        }
        if self.config.neural_ui {
            let cinematic = self.cinematic_background();
            neural_ui::paint_neural_space(ctx, cinematic);
            self.neural_title_bar(ctx);
        } else {
            paint_background(ctx, !self.linked, self.cinematic_background());
            self.title_bar(ctx);
        }
        if !self.linked {
            let auth_active = self.auth_overlay_active();
            if !auth_active || self.auth_phase == AuthPhase::Token {
                if self.config.neural_ui { self.neural_link_screen(ctx); } else { self.link_screen(ctx); }
            }
            if self.config.neural_ui {
                self.neural_auth_sequence(ctx);
            } else {
                self.auth_overlay(ctx);
            }
            self.update_overlay(ctx);
            self.settings_overlay(ctx);
            self.theme_overlay(ctx);
            if self.config.neural_ui { neural_ui::paint_neural_overlay(ctx); } else { paint_crt_overlay(ctx); }
            paint_window_frame(ctx);
            self.alert_overlay(ctx);
            self.handle_window_resize(ctx);
            self.maybe_save_geometry(ctx);
            ctx.request_repaint_after(Duration::from_millis(if auth_active { 16 } else { 33 }));
            return;
        }
        if self.config.neural_ui {
            self.neural_status_bar(ctx);
            self.neural_footer(ctx);
            self.neural_left_rail(ctx);
            self.neural_right_rail(ctx);
            self.neural_main_console(ctx);
        } else {
            self.status_bar(ctx);
            self.footer_bar(ctx);
            self.left_rail(ctx);
            self.right_rail(ctx);
            self.main_console(ctx);
        }
        if self.show_request {
            self.request_overlay(ctx);
        } else {
            self.brief_overlay(ctx);
            if self.brief_target.is_none() {
                self.mission_overlays(ctx);
                if self.complete_target.is_none() && self.rate_target.is_none() && self.cancel_target.is_none() && self.handover_target.is_none() {
                    self.operations_log_overlay(ctx);
                }
            }
        }
        self.notice_overlay(ctx);
        self.theme_overlay(ctx);
        self.update_overlay(ctx);
        self.settings_overlay(ctx);
        if self.config.neural_ui { neural_ui::paint_neural_overlay(ctx); } else { paint_crt_overlay(ctx); }
        paint_window_frame(ctx);
        self.alert_overlay(ctx);
        self.handle_window_resize(ctx);
        self.maybe_save_geometry(ctx);
        ctx.request_repaint_after(Duration::from_millis(33));
    }
}

// ---------------------------------------------------------------------------
// Visual helpers
// ---------------------------------------------------------------------------

fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let mut load = |name: &str, path: &str| {
        if let Ok(bytes) = fs::read(path) {
            fonts
                .font_data
                .insert(name.to_owned(), FontData::from_owned(bytes).into());
            true
        } else {
            false
        }
    };
    let has_display = load("bahnschrift", r"C:\Windows\Fonts\bahnschrift.ttf");
    let has_mono = load("cascadia", r"C:\Windows\Fonts\CascadiaMono.ttf");
    let has_cjk = load("simhei", r"C:\Windows\Fonts\simhei.ttf");
    let has_yahei = load("msyh", r"C:\Windows\Fonts\msyh.ttc");
    let has_malgun = load("malgun", r"C:\Windows\Fonts\malgun.ttf");
    let has_yugothic = load("yugothic", r"C:\Windows\Fonts\YuGothR.ttc");
    if let Some(family) = fonts.families.get_mut(&FontFamily::Proportional) {
        if has_display {
            family.insert(0, "bahnschrift".to_owned());
        }
        // Each CJK fallback is appended so Latin keeps the brand font while
        // Japanese and Korean notification lines still resolve to real glyphs.
        if has_yahei { family.push("msyh".to_owned()); }
        if has_yugothic { family.push("yugothic".to_owned()); }
        if has_malgun { family.push("malgun".to_owned()); }
        if has_cjk { family.push("simhei".to_owned()); }
    }
    if let Some(family) = fonts.families.get_mut(&FontFamily::Monospace) {
        if has_mono {
            family.insert(0, "cascadia".to_owned());
        }
        if has_yahei { family.push("msyh".to_owned()); }
        if has_yugothic { family.push("yugothic".to_owned()); }
        if has_malgun { family.push("malgun".to_owned()); }
        if has_cjk { family.push("simhei".to_owned()); }
    }
    ctx.set_fonts(fonts);
}

fn install_style(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG;
    visuals.window_fill = PANEL;
    visuals.extreme_bg_color = BG_DEEP;
    visuals.faint_bg_color = PANEL_2;
    visuals.override_text_color = Some(INK);
    visuals.selection.bg_fill = accent_faint();
    visuals.selection.stroke = Stroke::new(1.0, accent());
    visuals.hyperlink_color = accent();
    visuals.widgets.inactive.bg_fill = PANEL_2;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, LINE);
    visuals.widgets.hovered.bg_fill = ELEVATED;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, LINE_STRONG);
    visuals.widgets.active.bg_fill = accent_faint();
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, accent_dim());
    ctx.set_visuals(visuals);
    let mut style = (*ctx.style()).clone();
    let density = ui_density();
    style.spacing.item_spacing = egui::vec2(5.0 * density, 5.0 * density);
    style.spacing.button_padding = egui::vec2(8.0 * density, 4.0 * density);
    style.spacing.menu_margin = egui::Margin::same(6);
    style.spacing.scroll.floating = false;
    style.spacing.scroll.bar_width = 6.0;
    style.spacing.scroll.floating_width = 6.0;
    style.spacing.scroll.bar_inner_margin = 2.0;
    style.spacing.scroll.bar_outer_margin = 2.0;
    style.text_styles.insert(
        egui::TextStyle::Body,
        FontId::new(13.0 * font_scale(), FontFamily::Monospace),
    );
    style.text_styles.insert(
        egui::TextStyle::Button,
        FontId::new(12.0 * font_scale(), FontFamily::Monospace),
    );
    style.text_styles.insert(
        egui::TextStyle::Small,
        FontId::new(12.0, FontFamily::Monospace),
    );
    style.text_styles.insert(
        egui::TextStyle::Monospace,
        FontId::new(12.0, FontFamily::Monospace),
    );
    style.text_styles.insert(
        egui::TextStyle::Heading,
        FontId::new(17.0 * font_scale(), FontFamily::Proportional),
    );
    ctx.set_style(style);
}

static CINEMATIC_PANEL: OnceLock<RwLock<Option<TextureHandle>>> = OnceLock::new();

fn set_cinematic_panel_texture(texture: Option<TextureHandle>) {
    let cell = CINEMATIC_PANEL.get_or_init(|| RwLock::new(None));
    if let Ok(mut current) = cell.write() { *current = texture; }
}

pub(crate) fn cinematic_panel_texture() -> Option<TextureHandle> {
    CINEMATIC_PANEL.get_or_init(|| RwLock::new(None))
        .read()
        .ok()
        .and_then(|current| current.clone())
}

fn load_cinematic_texture(ctx: &egui::Context, bytes: &[u8], name: &'static str) -> Option<TextureHandle> {
    let image = image::load_from_memory(bytes).ok()?;
    // The cinematic plates are rendered at 2560x1440, but a 1920x1080
    // GPU texture is visually indistinguishable behind the HUD and saves
    // roughly 10 MB of VRAM per retained background.
    let image = if image.width() > 1920 || image.height() > 1080 {
        image.thumbnail(1920, 1080)
    } else {
        image
    };
    let image = image.to_rgba8();
    let size = [image.width() as usize, image.height() as usize];
    let color = egui::ColorImage::from_rgba_unmultiplied(size, image.as_raw());
    Some(ctx.load_texture(name, color, TextureOptions::LINEAR))
}

fn load_brand_texture(ctx: &egui::Context) -> Option<TextureHandle> {
    let bytes = include_bytes!("../assets/brand-mark.png");
    let image = image::load_from_memory(bytes).ok()?.to_rgba8();
    let size = [image.width() as usize, image.height() as usize];
    let color = egui::ColorImage::from_rgba_unmultiplied(size, image.as_raw());
    Some(ctx.load_texture("code-zero-brand", color, TextureOptions::LINEAR))
}

fn load_tray_icon() -> Option<tray_icon::TrayIcon> {
    let bytes = include_bytes!("../assets/window-icon.png");
    let image = image::load_from_memory(bytes).ok()?.to_rgba8();
    let icon = tray_icon::Icon::from_rgba(image.as_raw().to_vec(), image.width(), image.height()).ok()?;
    tray_icon::TrayIconBuilder::new()
        .with_tooltip("CODE ZERO / 现场终端")
        .with_icon(icon)
        .build()
        .ok()
}

fn load_window_icon() -> Option<egui::IconData> {
    let bytes = include_bytes!("../assets/window-icon.png");
    let image = image::load_from_memory(bytes).ok()?.to_rgba8();
    let width = image.width();
    let height = image.height();
    Some(egui::IconData {
        rgba: image.into_raw(),
        width,
        height,
    })
}


fn bg_hash(mut n: u32) -> f32 {
    n ^= n >> 16;
    n = n.wrapping_mul(0x7feb352d);
    n ^= n >> 15;
    n = n.wrapping_mul(0x846ca68b);
    n ^= n >> 16;
    (n & 0xffff) as f32 / 65535.0
}

fn bg_mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    Color32::from_rgb(
        (a.r() as f32 * (1.0 - t) + b.r() as f32 * t) as u8,
        (a.g() as f32 * (1.0 - t) + b.g() as f32 * t) as u8,
        (a.b() as f32 * (1.0 - t) + b.b() as f32 * t) as u8,
    )
}

fn bg_alpha(color: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
}

fn bg_smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn bg_arc(painter: &egui::Painter, center: Pos2, radius_x: f32, radius_y: f32, start: f32, end: f32, color: Color32, width: f32) {
    let mut points = Vec::with_capacity(56);
    for i in 0..=48 {
        let a = start + (end - start) * i as f32 / 48.0;
        points.push(center + Vec2::new(a.cos() * radius_x, a.sin() * radius_y));
    }
    painter.add(egui::Shape::line(points, Stroke::new(width, color)));
}

fn paint_background(ctx: &egui::Context, telemetry: bool, cinematic: Option<&TextureHandle>) {
    let painter = ctx.layer_painter(egui::LayerId::background());
    let rect = ctx.screen_rect();
    let time = ctx.input(|input| input.time) as f32;
    if let Some(texture) = cinematic {
        let pointer = ctx.input(|input| input.pointer.hover_pos()).unwrap_or(rect.center());
        let drift = egui::vec2(
            (time * 0.02).sin() * 5.0 + (pointer.x - rect.center().x) / rect.width() * 10.0,
            (time * 0.016).cos() * 3.0 + (pointer.y - rect.center().y) / rect.height() * 6.0,
        );
        let image_rect = Rect::from_center_size(rect.center() + drift, rect.size() * 1.06);
        painter.image(texture.id(), image_rect, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::from_rgba_unmultiplied(255, 255, 255, 218));
        painter.rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(1, 4, 6, 72));
        painter.rect_filled(Rect::from_min_max(rect.min, egui::pos2(rect.right(), rect.top() + rect.height() * 0.2)), 0.0, Color32::from_rgba_unmultiplied(0, 2, 4, 88));
        painter.rect_filled(Rect::from_min_max(egui::pos2(rect.left(), rect.bottom() - rect.height() * 0.24), rect.max), 0.0, Color32::from_rgba_unmultiplied(0, 2, 4, 128));
        return;
    }
    paint_background_rect(&painter, rect, time, telemetry);
}

fn paint_minimal_background(painter: &egui::Painter, rect: Rect, time: f32) {
    painter.rect_filled(rect, 0.0, Color32::from_rgb(5, 5, 6));
    let left = rect.left();
    let right = rect.right();
    let top = rect.top();
    let bottom = rect.bottom();
    let width = rect.width();
    let height = rect.height();
    let line = |alpha: u8| Color32::from_rgba_unmultiplied(226, 226, 226, alpha);

    // Edge instrumentation only. No starfield, no planet, no filled washes.
    painter.line_segment([egui::pos2(left, top), egui::pos2(left, bottom)], Stroke::new(1.0, line(16)));
    painter.line_segment([egui::pos2(right, top), egui::pos2(right, bottom)], Stroke::new(1.0, line(10)));
    for i in 0..=8 {
        let x = left + width * i as f32 / 8.0;
        let long = if i % 2 == 0 { 7.0 } else { 3.0 };
        painter.line_segment([egui::pos2(x, top), egui::pos2(x, top + long)], Stroke::new(1.0, line(24)));
        painter.line_segment([egui::pos2(x, bottom - long), egui::pos2(x, bottom)], Stroke::new(1.0, line(15)));
    }

    // One slow horizontal acquisition line; the only moving backdrop.
    let y = top + ((time * 17.0) % (height + 180.0)) - 90.0;
    for i in 0..3 {
        let alpha = match i { 0 => 22, 1 => 9, _ => 4 };
        painter.line_segment([egui::pos2(left, y + i as f32), egui::pos2(right, y + i as f32)], Stroke::new(1.0, line(alpha)));
    }
    let marker_x = left + width * (0.5 + 0.5 * (time * 0.045).sin());
    painter.line_segment([egui::pos2(marker_x, y - 4.0), egui::pos2(marker_x, y + 7.0)], Stroke::new(1.0, line(34)));

    // A single vertical signal rail, very quiet.
    let rail_x = left + width * 0.5 + (time * 9.0).sin() * 2.0;
    painter.line_segment([egui::pos2(rail_x, top + 18.0), egui::pos2(rail_x, top + 38.0)], Stroke::new(1.0, line(12)));
}

fn paint_background_rect(painter: &egui::Painter, rect: Rect, time: f32, telemetry: bool) {
    if is_minimal() {
        paint_minimal_background(painter, rect, time);
        return;
    }
    let palette = active_palette();
    let accent = palette.accent;
    let cyan = palette.cyan;
    let amber = palette.amber;
    let w = rect.width();
    let h = rect.height();
    let left = rect.left();
    let top = rect.top();
    let right = rect.right();
    let bottom = rect.bottom();

    // 1. Deep atmospheric gradient. Bands, not a flat fill, keep the surface
    // from looking like a plastic dashboard.
    let upper = Color32::from_rgb(3, 6, 9);
    let middle = Color32::from_rgb(7, 16, 20);
    let lower = Color32::from_rgb(2, 6, 9);
    let bands = 40;
    for i in 0..bands {
        let f = i as f32 / (bands - 1) as f32;
        let color = if f < 0.56 {
            bg_mix(upper, middle, bg_smooth(f / 0.56))
        } else {
            bg_mix(middle, lower, bg_smooth((f - 0.56) / 0.44))
        };
        let y0 = top + h * f;
        let y1 = top + h * (i + 1) as f32 / (bands - 1) as f32 + 1.0;
        painter.rect_filled(Rect::from_min_max(egui::pos2(left, y0), egui::pos2(right + 1.0, y1)), 0.0, color);
    }

    // 2. Needle-thin diffraction streaks. A handful of 1px lines reads as
    // optical glass; broad translucent polygons read as plastic.
    for shaft in 0..5 {
        let offset = (time * 0.22 + shaft as f32 * 29.0).sin() * 8.0;
        let x0 = left + w * (0.02 + shaft as f32 * 0.22) + offset;
        let x1 = x0 + w * 0.34;
        let alpha = 3u8.saturating_add((shaft % 3) as u8);
        painter.line_segment([egui::pos2(x0, top), egui::pos2(x1, bottom)], Stroke::new(0.8, bg_alpha(accent, alpha)));
        painter.line_segment([egui::pos2(x0 + 2.0, top), egui::pos2(x1 + 2.0, bottom)], Stroke::new(0.5, bg_alpha(cyan, 1)));
    }

    // 3. Parallax starfield. Stars are tiny, varied and sometimes have a
    // diffraction glint; the field is deliberately sparse.
    for i in 0..108u32 {
        let sx = bg_hash(i.wrapping_mul(17).wrapping_add(3));
        let sy = bg_hash(i.wrapping_mul(43).wrapping_add(11));
        let depth = bg_hash(i.wrapping_mul(91).wrapping_add(7));
        let drift = (time * (0.12 + depth * 0.22) + sx * 41.0).sin() * (1.0 + depth * 3.0);
        let x = left + (sx * w + drift).rem_euclid(w + 1.0);
        let y = top + sy * h * 0.82;
        let twinkle = ((time * (0.55 + depth * 0.9) + sy * 19.0).sin() * 0.5 + 0.5).powf(2.2);
        if twinkle < 0.10 { continue; }
        let alpha = (12.0 + twinkle * (30.0 + depth * 64.0)) as u8;
        let radius = 0.45 + depth * 0.85;
        painter.circle_filled(egui::pos2(x, y), radius, bg_alpha(Color32::from_rgb(210, 232, 232), alpha));
        if depth > 0.83 && twinkle > 0.55 {
            let glint = bg_alpha(Color32::from_rgb(228, 245, 242), 28);
            let arm = 4.0 + depth * 4.0;
            painter.line_segment([egui::pos2(x - arm, y), egui::pos2(x + arm, y)], Stroke::new(0.7, glint));
            painter.line_segment([egui::pos2(x, y - arm), egui::pos2(x, y + arm)], Stroke::new(0.7, glint));
        }
    }

    // 2c. Aurora curtains: sparse vertical filaments, not filled discs.
    for i in 0..40u32 {
        let x = left + w * (i as f32 / 39.0) + (time * 0.03 + i as f32 * 0.7).sin() * 14.0;
        let height = h * (0.06 + bg_hash(i * 29 + 5) * 0.34);
        let alpha = 1 + (bg_hash(i * 13 + 2) * 2.0) as u8;
        let color = if i % 7 == 0 { amber } else { cyan };
        painter.line_segment([egui::pos2(x, top + 2.0), egui::pos2(x + 2.0, top + height)], Stroke::new(0.55, bg_alpha(color, alpha)));
    }

    // 4. Orbital horizon / planetary limb. This gives the whole surface a
    // sense of scale instead of a generic grid wallpaper.
    let planet_center = egui::pos2(left + w * 0.56, top + h * 1.62);
    let planet_radius = h * 1.04;
    painter.circle_filled(planet_center, planet_radius, Color32::from_rgba_unmultiplied(2, 6, 9, 190));
    for layer in 0..5 {
        let radius = planet_radius + layer as f32 * 2.6;
        let alpha = (19u8).saturating_sub(layer as u8 * 3);
        painter.circle_stroke(planet_center, radius, Stroke::new(1.0, bg_alpha(accent, alpha)));
    }
    for halo in 0..4 {
        painter.circle_stroke(planet_center, planet_radius + 7.0 + halo as f32 * 9.0, Stroke::new(7.0, bg_alpha(cyan, 2)));
    }
    painter.circle_stroke(planet_center, planet_radius + 0.5, Stroke::new(1.1, bg_alpha(Color32::from_rgb(186, 230, 225), 42)));
    // Faint city lights / relay stations on the night side.
    for i in 0..14u32 {
        let a = 3.42 + bg_hash(i * 13 + 5) * 1.25;
        let r = planet_radius - 2.0 - bg_hash(i * 29 + 2) * 9.0;
        let p = planet_center + Vec2::new(a.cos() * r, a.sin() * r);
        if p.x > left && p.x < right && p.y > top && p.y < bottom {
            painter.circle_filled(p, 1.0 + bg_hash(i * 7) * 1.4, bg_alpha(amber, 26 + (bg_hash(i * 3) * 55.0) as u8));
        }
    }

    // 4b. Long-range orbital tracks. These are intentionally thin and
    // discontinuous so they read as projected trajectories, not decoration.
    for orbit in 0..3 {
        let mut points = Vec::with_capacity(70);
        for i in 0..=64 {
            let t = i as f32 / 64.0;
            let x = left - w * 0.08 + w * 1.16 * t;
            let y = top + h * (0.10 + orbit as f32 * 0.085) + h * 0.52 * t * t + (t * std::f32::consts::PI * 2.0 + time * 0.04 + orbit as f32).sin() * 5.0;
            points.push(egui::pos2(x, y));
        }
        painter.add(egui::Shape::line(points, Stroke::new(0.65, bg_alpha(cyan, 5u8 + orbit as u8))));
        let phase = (time * 0.014 + orbit as f32 * 0.31) % 1.0;
        let mx = left - w * 0.08 + w * 1.16 * phase;
        let my = top + h * (0.10 + orbit as f32 * 0.085) + h * 0.52 * phase * phase + (phase * std::f32::consts::PI * 2.0 + time * 0.04 + orbit as f32).sin() * 5.0;
        painter.circle_filled(egui::pos2(mx, my), 1.4, bg_alpha(amber, 75));
        painter.circle_stroke(egui::pos2(mx, my), 4.5, Stroke::new(0.6, bg_alpha(amber, 25)));
    }

    // 5. A slow tactical horizon grid, drawn on the planetary plane. Lines
    // converge instead of repeating as a flat toy grid.
    let horizon_y = top + h * 0.64;
    let vanish = egui::pos2(left + w * 0.57, horizon_y);
    for i in 0..22 {
        let x_bottom = left - w * 0.25 + i as f32 * w * 0.075;
        let alpha = 4u8.saturating_add((i % 4) as u8);
        painter.line_segment([vanish, egui::pos2(x_bottom, bottom + 2.0)], Stroke::new(0.7, bg_alpha(accent, alpha)));
    }
    for i in 0..18 {
        let t = (i as f32 + 1.0) / 18.0;
        let y = horizon_y + (bottom - horizon_y) * t.powf(2.15);
        let alpha = (3.0 + t * 10.0) as u8;
        painter.line_segment([egui::pos2(left, y), egui::pos2(right, y)], Stroke::new(0.7, bg_alpha(accent, alpha)));
    }

    // 6. Distant radar array: thin rings, bearing ticks and a slow sweep.
    let radar = egui::pos2(left + w * 0.78, top + h * 0.255);
    let radar_radius = (w.min(h) * 0.145).clamp(82.0, 148.0);
    for ring in 1..=4 {
        painter.circle_stroke(radar, radar_radius * ring as f32 / 4.0, Stroke::new(0.8, bg_alpha(accent, 14u8.saturating_add(ring as u8 * 4))));
    }
    painter.line_segment([egui::pos2(radar.x - radar_radius, radar.y), egui::pos2(radar.x + radar_radius, radar.y)], Stroke::new(0.7, bg_alpha(accent, 12)));
    painter.line_segment([egui::pos2(radar.x, radar.y - radar_radius), egui::pos2(radar.x, radar.y + radar_radius)], Stroke::new(0.7, bg_alpha(accent, 12)));
    for tick in 0..24 {
        let a = tick as f32 / 24.0 * std::f32::consts::TAU;
        let inner = radar_radius * if tick % 6 == 0 { 0.84 } else { 0.92 };
        painter.line_segment([
            radar + Vec2::new(a.cos() * inner, a.sin() * inner),
            radar + Vec2::new(a.cos() * radar_radius, a.sin() * radar_radius),
        ], Stroke::new(0.7, bg_alpha(accent, if tick % 6 == 0 { 20 } else { 9 })));
    }
    let sweep = time * 0.32;
    for trail in 0..10 {
        let a = sweep - trail as f32 * 0.027;
        let alpha = (28u8).saturating_sub(trail as u8 * 2);
        let end = radar + Vec2::new(a.cos() * radar_radius * 0.98, a.sin() * radar_radius * 0.98);
        painter.line_segment([radar, end], Stroke::new(0.8, bg_alpha(accent, alpha)));
    }
    if let Some(blip_a) = (0..4).map(|i| 0.7 + bg_hash(i * 17 + 3) * 5.0).find(|a| ((time * 0.12 + a) % 6.28) < 0.45) {
        let p = radar + Vec2::new(blip_a.cos() * radar_radius * 0.62, blip_a.sin() * radar_radius * 0.62);
        painter.circle_filled(p, 2.0, bg_alpha(amber, 100));
        painter.circle_stroke(p, 5.0 + (time * 8.0).sin().abs() * 3.0, Stroke::new(0.7, bg_alpha(amber, 36)));
    }

    // 7. Sparse telemetry contour lines in the upper field.
    for line in 0..3 {
        let mut pts = Vec::with_capacity(64);
        for i in 0..=48 {
            let t = i as f32 / 48.0;
            let x = left + w * (0.03 + t * 0.94);
            let wave = (t * 8.0 + time * (0.10 + line as f32 * 0.012) + line as f32 * 1.7).sin();
            let y = top + h * (0.37 + line as f32 * 0.055) + wave * (4.0 + line as f32 * 3.0);
            pts.push(egui::pos2(x, y));
        }
        painter.add(egui::Shape::line(pts, Stroke::new(0.7, bg_alpha(cyan, 5u8.saturating_add(line as u8 * 2)))));
    }

    // 8. Slow sensor sweep band.
    let scan_y = top + ((time * 18.0) % (h + 240.0)) - 120.0;
    for i in 0..12 {
        let y = scan_y + i as f32 * 2.0;
        let alpha = if i < 6 { i as u8 * 2 } else { (11 - i) as u8 * 2 };
        painter.line_segment([egui::pos2(left, y), egui::pos2(right, y)], Stroke::new(1.0, bg_alpha(cyan, alpha)));
    }

    // 10. Reticle / HUD registration marks.
    let reticle = egui::pos2(left + w * 0.30, top + h * 0.52);
    let reticle_color = bg_alpha(accent, 15);
    for corner in 0..4 {
        let p = match corner {
            0 => reticle + Vec2::new(-110.0, -62.0),
            1 => reticle + Vec2::new(110.0, -62.0),
            2 => reticle + Vec2::new(-110.0, 62.0),
            _ => reticle + Vec2::new(110.0, 62.0),
        };
        let sx = if corner == 0 || corner == 2 { 13.0 } else { -13.0 };
        let sy = if corner < 2 { 9.0 } else { -9.0 };
        painter.line_segment([p, egui::pos2(p.x + sx, p.y)], Stroke::new(0.7, reticle_color));
        painter.line_segment([p, egui::pos2(p.x, p.y + sy)], Stroke::new(0.7, reticle_color));
    }
    painter.line_segment([egui::pos2(reticle.x - 18.0, reticle.y), egui::pos2(reticle.x + 18.0, reticle.y)], Stroke::new(0.6, bg_alpha(accent, 10)));
    painter.line_segment([egui::pos2(reticle.x, reticle.y - 12.0), egui::pos2(reticle.x, reticle.y + 12.0)], Stroke::new(0.6, bg_alpha(accent, 10)));

    // 11. Edge registration text and fine brackets. This is the kind of
    // telemetry that makes a tactical display feel inhabited.
    if telemetry {
        let faint = bg_alpha(accent, 22);
        painter.text(egui::pos2(left + 16.0, bottom - 14.0), Align2::LEFT_BOTTOM, "轨道中继 07 // 传感器阵列", FontId::monospace(12.0), faint);
        painter.text(egui::pos2(right - 16.0, bottom - 14.0), Align2::RIGHT_BOTTOM, "纬度 00.000  经度 00.000  //  跟踪锁定", FontId::monospace(12.0), faint);
        painter.text(egui::pos2(left + 16.0, top + 10.0), Align2::LEFT_TOP, "系统 // 深空", FontId::monospace(12.0), bg_alpha(accent, 16));
        painter.text(egui::pos2(right - 16.0, top + 10.0), Align2::RIGHT_TOP, "数据流 07  //  已加密", FontId::monospace(12.0), bg_alpha(accent, 16));
    }
    let bracket = bg_alpha(accent, 26);
    for (x, y, sx, sy) in [
        (left + 10.0, top + 10.0, 1.0, 1.0),
        (right - 10.0, top + 10.0, -1.0, 1.0),
        (left + 10.0, bottom - 10.0, 1.0, -1.0),
        (right - 10.0, bottom - 10.0, -1.0, -1.0),
    ] {
        painter.line_segment([egui::pos2(x, y), egui::pos2(x + sx * 26.0, y)], Stroke::new(0.8, bracket));
        painter.line_segment([egui::pos2(x, y), egui::pos2(x, y + sy * 18.0)], Stroke::new(0.8, bracket));
    }

    // 12. Film grain; scanlines are applied once in the foreground overlay.
    for i in 0..36u32 {
        let x = left + bg_hash(i * 31 + 1) * w;
        let g_y = top + bg_hash(i * 57 + 13) * h;
        let alpha = 3 + (bg_hash(i * 7 + 5) * 8.0) as u8;
        painter.rect_filled(Rect::from_min_size(egui::pos2(x, g_y), Vec2::splat(1.0)), 0.0, Color32::from_rgba_unmultiplied(190, 215, 210, alpha));
    }

    // 13. Vignette: layered edge falloff.
    for i in 0..18 {
        let inset = i as f32 * 11.0;
        let alpha = (2.0 + i as f32 * 0.45) as u8;
        painter.rect_stroke(rect.shrink(inset), 0.0, Stroke::new(13.0, Color32::from_rgba_unmultiplied(1, 4, 6, alpha)), egui::StrokeKind::Inside);
    }
}

fn paint_grid(ui: &egui::Ui, step: f32) {
    let rect = ui.max_rect();
    let painter = ui.painter();
    let mut x = rect.left();
    while x < rect.right() {
        painter.line_segment(
            [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
            Stroke::new(1.0, GRID),
        );
        x += step;
    }
    let mut y = rect.top();
    while y < rect.bottom() {
        painter.line_segment(
            [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
            Stroke::new(1.0, GRID),
        );
        y += step;
    }
}

fn card(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::none()
        .fill(PANEL)
        .stroke(Stroke::new(1.0, LINE))
        .show(ui, |ui| {
            ui.add_space(12.0);
            add(ui);
            ui.add_space(12.0);
        });
}

fn section_label(ui: &mut egui::Ui, label: &str, sub: &str) {
    ui.vertical(|ui| {
        ui.label(
            RichText::new(label)
                .font(FontId::monospace(12.0))
                .color(accent()),
        );
        ui.label(
            RichText::new(sub)
                .font(FontId::monospace(12.0))
                .color(FAINT),
        );
    });
}

fn meta_row(ui: &mut egui::Ui, label: &str, value: String, color: Color32) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(label)
                .font(FontId::monospace(12.0))
                .color(FAINT),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new(value)
                    .font(FontId::monospace(12.0))
                    .color(color),
            );
        });
    });
    ui.add_space(4.0);
}

fn status_row(ui: &mut egui::Ui, label: &str, value: impl Into<String>, color: Color32) {
    let value = value.into();
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(label)
                .font(FontId::monospace(12.0))
                .color(FAINT),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new(value)
                    .font(FontId::monospace(12.0))
                    .color(color),
            );
        });
    });
    ui.add_space(6.0);
}

fn hotkey_row(ui: &mut egui::Ui, keys: &str, action: &str, color: Color32) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(keys)
                .font(FontId::monospace(12.0))
                .color(color),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new(action)
                    .font(FontId::proportional(12.0))
                    .color(MUTED),
            );
        });
    });
    ui.add_space(7.0);
}

fn sequence_row(ui: &mut egui::Ui, number: &str, title: &str, sub: &str, color: Color32) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(number)
                .font(FontId::monospace(12.0))
                .color(color),
        );
        ui.add_space(7.0);
        ui.vertical(|ui| {
            ui.label(
                RichText::new(title)
                    .font(FontId::proportional(13.0))
                    .color(INK_SOFT),
            );
            ui.label(
                RichText::new(sub)
                    .font(FontId::monospace(12.0))
                    .color(FAINT),
            );
        });
    });
    ui.add_space(9.0);
}

fn meta_chip(ui: &mut egui::Ui, label: &str, value: impl Into<String>, color: Color32) {
    let value = value.into();
    ui.vertical(|ui| {
        ui.label(
            RichText::new(label)
                .font(FontId::monospace(12.0))
                .color(FAINT),
        );
        ui.label(
            RichText::new(value)
                .font(FontId::monospace(12.0))
                .color(color),
        );
    });
}

fn live_dot(ui: &mut egui::Ui, color: Color32, radius: f32) {
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(radius * 2.0 + 2.0, radius * 2.0 + 2.0),
        Sense::hover(),
    );
    ui.painter().circle_filled(rect.center(), radius, color);
}

fn primary_button(label: &str) -> egui::Button<'static> {
    egui::Button::new(
        RichText::new(label.to_owned())
            .font(FontId::monospace(13.0))
            .color(Color32::from_rgb(22, 7, 4)),
    )
    .fill(danger())
    .stroke(Stroke::new(1.0, danger()))
    .min_size(egui::vec2(0.0, 38.0))
}

fn ghost_button(label: &str) -> egui::Button<'static> {
    egui::Button::new(
        RichText::new(label.to_owned())
            .font(FontId::monospace(12.0))
            .color(accent()),
    )
    .fill(Color32::TRANSPARENT)
    .stroke(Stroke::new(1.0, LINE_STRONG))
    .min_size(egui::vec2(0.0, 38.0))
}

fn signal_ghost_button(label: &str) -> egui::Button<'static> {
    egui::Button::new(
        RichText::new(label.to_owned())
            .font(FontId::monospace(12.0))
            .color(amber()),
    )
    .fill(Color32::TRANSPARENT)
    .stroke(Stroke::new(
        1.0,
        Color32::from_rgba_premultiplied(255, 196, 107, 60),
    ))
    .min_size(egui::vec2(0.0, 38.0))
}

fn paint_ecg(ui: &mut egui::Ui, height: f32, color: Color32, time: f64) {
    let width = ui.available_width();
    let (response, painter) = ui.allocate_painter(egui::vec2(width, height), Sense::hover());
    let rect = response.rect;
    let baseline = rect.center().y;
    painter.line_segment(
        [
            egui::pos2(rect.left(), baseline),
            egui::pos2(rect.right(), baseline),
        ],
        Stroke::new(1.0, LINE),
    );
    let mut points = Vec::new();
    let steps = 180;
    for i in 0..=steps {
        let x = rect.left() + rect.width() * (i as f32 / steps as f32);
        let phase = ((i as f64 / steps as f64) * 4.0 + time * 0.38) % 1.0;
        let pulse = if (0.18..0.22).contains(&phase) {
            (phase - 0.18) / 0.04
        } else if (0.22..0.26).contains(&phase) {
            1.0 - (phase - 0.22) / 0.04
        } else {
            0.0
        };
        let y = baseline - (pulse as f32 * height * 0.36) + (((phase * 14.0).sin() as f32) * 1.2);
        points.push(egui::pos2(x, y));
    }
    for pair in points.windows(2) {
        painter.line_segment([pair[0], pair[1]], Stroke::new(1.2, color));
    }
    painter.circle_filled(egui::pos2(rect.right() - 6.0, baseline), 2.5, color);
}

#[cfg(target_os = "windows")]
fn wide_string(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(target_os = "windows")]
#[link(name = "shell32")]
extern "system" {
    fn ShellExecuteW(
        hwnd: *mut std::ffi::c_void,
        operation: *const u16,
        file: *const u16,
        parameters: *const u16,
        directory: *const u16,
        show_cmd: i32,
    ) -> *mut std::ffi::c_void;
}

pub(crate) fn open_url(url: &str) {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        // cmd.exe /C start is the most reliable path for shell associations
        // and also works when ShellExecuteW cannot find a browser handle.
        let mut command = std::process::Command::new("cmd.exe");
        command.args(["/C", "start", "", url]);
        command.creation_flags(0x0800_0000);
        if command.spawn().is_ok() {
            return;
        }
        let operation = wide_string("open");
        let file = wide_string(url);
        let result = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                operation.as_ptr(),
                file.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                1,
            )
        };
        if result as isize <= 32 {
            let _ = std::process::Command::new("rundll32.exe")
                .args(["url.dll,FileProtocolHandler", url])
                .creation_flags(0x0800_0000)
                .spawn();
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    }
}

#[cfg(target_os = "windows")]
#[link(name = "kernel32")]
extern "system" {
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut std::ffi::c_void;
    fn WaitForSingleObject(handle: *mut std::ffi::c_void, milliseconds: u32) -> u32;
    fn CloseHandle(handle: *mut std::ffi::c_void) -> i32;
}

#[cfg(target_os = "windows")]
fn run_update_helper(args: &[String]) -> ! {
    let target = PathBuf::from(args.get(2).cloned().unwrap_or_default());
    let new_exe = PathBuf::from(args.get(3).cloned().unwrap_or_default());
    let pid = args.get(4).and_then(|value| value.parse::<u32>().ok()).unwrap_or(0);
    let expected = args.get(5).cloned().unwrap_or_default();
    if target.as_os_str().is_empty() || new_exe.as_os_str().is_empty() {
        std::process::exit(2);
    }
    if pid > 0 {
        unsafe {
            let handle = OpenProcess(0x0010_0000, 0, pid);
            if !handle.is_null() {
                let _ = WaitForSingleObject(handle, 30_000);
                let _ = CloseHandle(handle);
            } else {
                std::thread::sleep(Duration::from_millis(1800));
            }
        }
    }
    let result = apply_update_files(&target, &new_exe, &expected);
    if let Err(error) = &result {
        let log_dir = target.parent().unwrap_or_else(|| Path::new("."));
        let _ = fs::write(log_dir.join("update-error.log"), format!("{}", error));
    }
    let mut command = std::process::Command::new(&target);
    if result.is_ok() {
        command.arg("--post-update");
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    let _ = command.spawn();
    std::process::exit(0);
}

#[cfg(target_os = "windows")]
fn apply_update_files(target: &Path, new_exe: &Path, expected: &str) -> Result<(), String> {
    let data = fs::read(new_exe).map_err(|error| format!("无法读取更新包：{error}"))?;
    let digest = format!("{:x}", Sha256::digest(&data));
    if digest != normalize_sha(expected) {
        return Err("更新包校验失败。".to_owned());
    }
    let file_name = target.file_name().and_then(|value| value.to_str()).unwrap_or("CodeZeroCompanion.exe");
    let backup = target.with_file_name(format!("{file_name}.old"));
    let _ = fs::remove_file(&backup);
    let mut moved = false;
    for _ in 0..80 {
        match fs::rename(target, &backup) {
            Ok(()) => {
                moved = true;
                break;
            }
            Err(_) => std::thread::sleep(Duration::from_millis(250)),
        }
    }
    if !moved {
        return Err("无法替换旧程序文件：文件仍被占用。".to_owned());
    }
    let write = fs::write(target, &data);
    if write.is_err() {
        let _ = fs::rename(&backup, target);
        return Err(format!("无法写入新程序：{}", write.err().map(|error| error.to_string()).unwrap_or_default()));
    }
    let verify = fs::read(target).map(|bytes| format!("{:x}", Sha256::digest(&bytes)) == digest).unwrap_or(false);
    if !verify {
        let _ = fs::rename(&backup, target);
        return Err("新程序写入后校验失败。".to_owned());
    }
    let _ = fs::remove_file(&backup);
    let _ = fs::remove_file(new_exe);
    Ok(())
}

// Eliminate the DWM minimize/restore thumbnail animation. A borderless glow
// window uses a low-resolution compositor snapshot for that transition, which
// appears as a blurred, oversized frame for a few hundred milliseconds.
#[cfg(target_os = "windows")]
fn disable_dwm_transitions(cc: &eframe::CreationContext<'_>) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: isize,
            dw_attribute: u32,
            pv: *const std::ffi::c_void,
            cb: u32,
        ) -> i32;
    }

    const DWMWA_TRANSITIONS_FORCEDISABLED: u32 = 3;
    let Ok(handle) = cc.window_handle() else { return; };
    let RawWindowHandle::Win32(win32) = handle.as_raw() else { return; };
    let enabled: i32 = 1;
    let _ = unsafe {
        DwmSetWindowAttribute(
            win32.hwnd.get(),
            DWMWA_TRANSITIONS_FORCEDISABLED,
            &enabled as *const i32 as *const std::ffi::c_void,
            std::mem::size_of::<i32>() as u32,
        )
    };
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    #[cfg(target_os = "windows")]
    if args.get(1).map(|value| value.as_str()) == Some("--apply-update") {
        run_update_helper(&args);
    }
    let post_update = args.iter().any(|value| value == "--post-update");
    cleanup_update_artifacts();
    let saved = load_config();
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size(saved.window_size.map(|[w, h]| [w.max(MIN_WINDOW_WIDTH), h.max(MIN_WINDOW_HEIGHT)]).unwrap_or([1180.0, 820.0]))
        .with_min_inner_size([MIN_WINDOW_WIDTH, MIN_WINDOW_HEIGHT])
        .with_decorations(false)
        .with_resizable(true)
        .with_title("CODE ZERO / 现场终端");
    if let Some([x, y]) = saved.window_pos {
        if x.is_finite() && y.is_finite() {
            viewport = viewport.with_position([x, y]);
        }
    }
    if saved.window_maximized && !saved.window_fullscreen {
        viewport = viewport.with_maximized(true);
    }
    if saved.window_fullscreen {
        viewport = viewport.with_fullscreen(true);
    }
    if let Some(icon) = load_window_icon() {
        viewport = viewport.with_icon(Arc::new(icon));
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    let result = eframe::run_native(
        "CODE ZERO / 现场终端",
        options,
        Box::new(move |cc| Ok(Box::new(CompanionApp::new(cc, post_update)))),
    );
    if let Err(error) = &result {
        let _ = fs::write(
            config_dir().join("startup-error.log"),
            format!("{}", error),
        );
    }
    result
}

