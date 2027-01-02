// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Valdecir Junior

//! Tabela das ferramentas (nome, ícone, tecla) e o que o painel de cada uma oferece.

use crate::annot::Tool;
use crate::i18n::n;
use crate::icons::Icon;
use eframe::egui::Key;

pub struct ToolInfo {
    pub tool: Tool,
    pub icon: Icon,
    pub name: &'static str,
    pub key: Key,
    pub key_label: &'static str,
}

pub const TOOLS: [ToolInfo; 10] = [
    ToolInfo {
        tool: Tool::Select,
        icon: Icon::Select,
        name: n("Mover"),
        key: Key::Num1,
        key_label: n("1 ou M"),
    },
    ToolInfo {
        tool: Tool::Pen,
        icon: Icon::Pen,
        name: n("Lápis"),
        key: Key::Num2,
        key_label: "2",
    },
    ToolInfo {
        tool: Tool::Line,
        icon: Icon::Line,
        name: n("Linha"),
        key: Key::Num3,
        key_label: "3",
    },
    ToolInfo {
        tool: Tool::Arrow,
        icon: Icon::Arrow,
        name: n("Seta"),
        key: Key::Num4,
        key_label: "4",
    },
    ToolInfo {
        tool: Tool::Rect,
        icon: Icon::Rect,
        name: n("Retângulo"),
        key: Key::Num5,
        key_label: "5",
    },
    ToolInfo {
        tool: Tool::Ellipse,
        icon: Icon::Ellipse,
        name: n("Círculo"),
        key: Key::Num6,
        key_label: "6",
    },
    ToolInfo {
        tool: Tool::Highlight,
        icon: Icon::Highlight,
        name: n("Marca-texto"),
        key: Key::Num7,
        key_label: "7",
    },
    ToolInfo {
        tool: Tool::Text,
        icon: Icon::Text,
        name: n("Texto"),
        key: Key::Num8,
        key_label: "8",
    },
    ToolInfo {
        tool: Tool::Number,
        icon: Icon::Number,
        name: n("Número"),
        key: Key::Num9,
        key_label: "9",
    },
    ToolInfo {
        tool: Tool::Redact,
        icon: Icon::Pixelate,
        name: n("Ocultar"),
        key: Key::Num0,
        key_label: "0",
    },
];

pub fn info(t: Tool) -> &'static ToolInfo {
    TOOLS.iter().find(|i| i.tool == t).unwrap_or(&TOOLS[0])
}

/// O que o painel de uma ferramenta oferece.
#[derive(Clone, Copy)]
pub struct Opts {
    pub color: bool,
    /// Rótulo do controle de tamanho, se houver.
    pub size: Option<&'static str>,
    pub dash: bool,
    pub shadow: bool,
    pub label: bool,
    pub fill: bool,
    /// Escolha entre tarja e pixelar.
    pub redact: bool,
}

pub fn options(t: Tool) -> Option<Opts> {
    let base = Opts {
        color: true,
        size: Some(n("Espessura")),
        dash: false,
        shadow: true,
        label: false,
        fill: false,
        redact: false,
    };
    match t {
        Tool::Select => None,
        Tool::Redact => Some(Opts {
            size: None,
            shadow: false,
            redact: true,
            ..base
        }),
        Tool::Pen => Some(base),
        Tool::Line | Tool::Arrow => Some(Opts { dash: true, ..base }),
        Tool::Rect | Tool::Ellipse => Some(Opts {
            dash: true,
            fill: true,
            ..base
        }),
        Tool::Highlight => Some(Opts {
            size: None,
            shadow: false,
            ..base
        }),
        Tool::Text => Some(Opts {
            size: Some(n("Tamanho")),
            label: true,
            ..base
        }),
        Tool::Number => Some(Opts {
            size: Some(n("Tamanho")),
            ..base
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{STYLED_TOOLS, tool_key};

    #[test]
    fn every_tool_is_listed_once() {
        for (i, a) in TOOLS.iter().enumerate() {
            assert!(
                TOOLS
                    .iter()
                    .skip(i + 1)
                    .all(|b| b.tool != a.tool && b.key != a.key),
                "{}",
                a.name
            );
        }
    }

    #[test]
    fn styled_tools_are_exactly_the_ones_with_options() {
        for t in TOOLS.iter().map(|i| i.tool) {
            assert_eq!(options(t).is_some(), STYLED_TOOLS.contains(&t), "{t:?}");
            assert_eq!(tool_key(t).is_some(), STYLED_TOOLS.contains(&t), "{t:?}");
        }
    }
}
