//! Panel/bar configuration — waybar-style JSON model for SigmaOS panels.
//!
//! A panel config describes one bar instance:
//!
//! ```json
//! {
//!   "position": "top",
//!   "height": 26,
//!   "modules-left": ["workspaces", "hyprland/window"],
//!   "modules-center": ["clock"],
//!   "modules-right": ["cpu", "memory", "battery", "tray"],
//!   "defaults": { "interval": 5 }
//! }
//! ```
//!
//! Multiple named panels live in a `panels` map; `default` is the panel
//! used when none is specified (waybar multi-monitor convention).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Errors for panel config operations.
#[derive(Debug)]
pub enum PanelError {
    Io(std::io::Error),
    Json(serde_json::Error),
    /// Referenced module name is empty
    EmptyModule,
    /// Unknown position value
    BadPosition(String),
    /// Panel name not found
    NoPanel(String),
}

impl std::fmt::Display for PanelError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(e) => write!(f, "i/o: {e}"),
            Self::Json(e) => write!(f, "json: {e}"),
            Self::EmptyModule => write!(f, "empty module name"),
            Self::BadPosition(p) => write!(f, "unknown position '{p}' (top/bottom/left/right)"),
            Self::NoPanel(n) => write!(f, "no panel named '{n}'"),
        }
    }
}

impl std::error::Error for PanelError {}

impl From<std::io::Error> for PanelError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

impl From<serde_json::Error> for PanelError {
    fn from(e: serde_json::Error) -> Self {
        Self::Json(e)
    }
}

/// Bar edge position.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Position {
    Top,
    Bottom,
    Left,
    Right,
}

impl Position {
    /// Parse a position string.
    pub fn parse(s: &str) -> Result<Self, PanelError> {
        match s.to_ascii_lowercase().as_str() {
            "top" => Ok(Self::Top),
            "bottom" => Ok(Self::Bottom),
            "left" => Ok(Self::Left),
            "right" => Ok(Self::Right),
            other => Err(PanelError::BadPosition(other.to_string())),
        }
    }

    /// All positions.
    pub const ALL: [Position; 4] = [Self::Top, Self::Bottom, Self::Left, Self::Right];
}

impl std::fmt::Display for Position {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Top => "top",
            Self::Bottom => "bottom",
            Self::Left => "left",
            Self::Right => "right",
        })
    }
}

/// One panel/bar instance.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Panel {
    /// Output name to bind to ("*" or absent = all outputs).
    #[serde(default)]
    pub output: Option<String>,
    /// Bar position.
    #[serde(default = "default_position")]
    pub position: Position,
    /// Bar thickness in px (ignored for left/right which use width).
    #[serde(default = "default_height")]
    pub height: u32,
    /// Width for vertical bars.
    #[serde(default)]
    pub width: Option<u32>,
    /// Module names per layout zone.
    #[serde(default, rename = "modules-left")]
    pub modules_left: Vec<String>,
    #[serde(default, rename = "modules-center")]
    pub modules_center: Vec<String>,
    #[serde(default, rename = "modules-right")]
    pub modules_right: Vec<String>,
    /// Per-module overrides keyed by module name.
    #[serde(default)]
    pub module_config: BTreeMap<String, serde_json::Value>,
    /// Defaults applied to all modules.
    #[serde(default)]
    pub defaults: serde_json::Value,
    /// Whether this panel is enabled.
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Arbitrary extra keys preserved.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

fn default_position() -> Position {
    Position::Top
}

fn default_height() -> u32 {
    26
}

fn default_true() -> bool {
    true
}

impl Default for Panel {
    fn default() -> Self {
        Self {
            output: None,
            position: Position::Top,
            height: 26,
            width: None,
            modules_left: Vec::new(),
            modules_center: Vec::new(),
            modules_right: Vec::new(),
            module_config: BTreeMap::new(),
            defaults: serde_json::json!({}),
            enabled: true,
            extra: BTreeMap::new(),
        }
    }
}

impl Panel {
    /// All module names in layout order.
    pub fn modules(&self) -> impl Iterator<Item = &str> {
        self.modules_left
            .iter()
            .chain(&self.modules_center)
            .chain(&self.modules_right)
            .map(String::as_str)
    }

    /// Total module count.
    pub fn module_count(&self) -> usize {
        self.modules_left.len() + self.modules_center.len() + self.modules_right.len()
    }

    /// Validate module names and position.
    pub fn validate(&self) -> Result<(), PanelError> {
        for m in self.modules() {
            if m.trim().is_empty() {
                return Err(PanelError::EmptyModule);
            }
        }
        Ok(())
    }
}

/// The whole bar config: named panels.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BarConfig {
    /// Named panels; "default" is the fallback.
    #[serde(default)]
    pub panels: BTreeMap<String, Panel>,
}

impl BarConfig {
    /// Parse bar config JSON text.
    pub fn parse(text: &str) -> Result<Self, PanelError> {
        let cfg: Self = serde_json::from_str(text)?;
        Ok(cfg)
    }

    /// Load from a file.
    pub fn load(path: &Path) -> Result<Self, PanelError> {
        let text = std::fs::read_to_string(path)?;
        Self::parse(&text)
    }

    /// Serialize to pretty JSON.
    pub fn to_json(&self) -> Result<String, PanelError> {
        Ok(serde_json::to_string_pretty(self)?)
    }

    /// Get a panel by name, falling back to "default".
    pub fn panel(&self, name: &str) -> Result<&Panel, PanelError> {
        self.panels
            .get(name)
            .or_else(|| self.panels.get("default"))
            .ok_or_else(|| PanelError::NoPanel(name.to_string()))
    }

    /// The default panel.
    pub fn default_panel(&self) -> Result<&Panel, PanelError> {
        self.panel("default")
    }

    /// All enabled panels.
    pub fn enabled_panels(&self) -> impl Iterator<Item = (&String, &Panel)> {
        self.panels.iter().filter(|(_, p)| p.enabled)
    }
}

/// Default config path candidates (XDG then /etc).
pub fn default_paths() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Ok(x) = std::env::var("XDG_CONFIG_HOME") {
        let xdg = PathBuf::from(x);
        v.push(xdg.join("hypr/panels.json"));
        v.push(xdg.join("panels/panels.json"));
    }
    if let Ok(h) = std::env::var("HOME") {
        let home = PathBuf::from(h);
        v.push(home.join(".config/hypr/panels.json"));
        v.push(home.join(".config/panels/panels.json"));
    }
    v.push(PathBuf::from("/etc/xdg/hypr/panels.json"));
    v.push(PathBuf::from("/etc/panels/panels.json"));
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{
        "panels": {
            "default": {
                "position": "top",
                "height": 28,
                "modules-left": ["workspaces", "hyprland/window"],
                "modules-center": ["clock"],
                "modules-right": ["cpu", "memory", "tray"]
            },
            "dp-1": {
                "output": "DP-1",
                "position": "bottom",
                "modules-left": ["tray"]
            }
        }
    }"#;

    #[test]
    fn parses_waybar_style() {
        let cfg = BarConfig::parse(SAMPLE).unwrap();
        assert_eq!(cfg.panels.len(), 2);
        let p = cfg.default_panel().unwrap();
        assert_eq!(p.position, Position::Top);
        assert_eq!(p.height, 28);
        assert_eq!(p.module_count(), 6);
        assert_eq!(p.modules_left[0], "workspaces");
        p.validate().unwrap();
    }

    #[test]
    fn json_roundtrip() {
        let cfg = BarConfig::parse(SAMPLE).unwrap();
        let text = cfg.to_json().unwrap();
        let cfg2 = BarConfig::parse(&text).unwrap();
        assert_eq!(cfg.panels.len(), cfg2.panels.len());
    }

    #[test]
    fn panel_fallback() {
        let cfg = BarConfig::parse(SAMPLE).unwrap();
        // "dp-1" exists; unknown name falls back to default
        assert!(cfg.panel("dp-1").is_ok());
        assert!(cfg.panel("nonexistent").is_ok()); // default fallback
        let empty = BarConfig::default();
        assert!(empty.panel("x").is_err());
    }

    #[test]
    fn bad_position_rejected_at_use() {
        assert!(Position::parse("middle").is_err());
        assert_eq!(Position::parse("BOTTOM").unwrap(), Position::Bottom);
    }
}
