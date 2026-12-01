//! TeX Greek/operator symbol tables, `\big` delimiter scales, Unicode Mathematical
//! Alphanumeric mapping, and Knuth `1/18 em` (`mu`) inter-atom spacing matrix.

use crate::tex_types::{Class, Variant};

/// Map a TeX symbol command name (`\alpha`, `\Gamma`, `\cdot`, `\le`, ...) to Unicode.
pub(crate) fn symbol(name: &str) -> Option<char> {
    Some(match name {
        "alpha" => 'α',
        "beta" => 'β',
        "gamma" => 'γ',
        "delta" => 'δ',
        "epsilon" => 'ϵ',
        "varepsilon" => 'ε',
        "zeta" => 'ζ',
        "eta" => 'η',
        "theta" => 'θ',
        "vartheta" => 'ϑ',
        "iota" => 'ι',
        "kappa" => 'κ',
        "lambda" => 'λ',
        "mu" => 'μ',
        "nu" => 'ν',
        "xi" => 'ξ',
        "pi" => 'π',
        "varpi" => 'ϖ',
        "rho" => 'ρ',
        "varrho" => 'ϱ',
        "sigma" => 'σ',
        "varsigma" => 'ς',
        "tau" => 'τ',
        "upsilon" => 'υ',
        "phi" => 'ϕ',
        "varphi" => 'φ',
        "chi" => 'χ',
        "psi" => 'ψ',
        "omega" => 'ω',
        "Gamma" => 'Γ',
        "Delta" => 'Δ',
        "Theta" => 'Θ',
        "Lambda" => 'Λ',
        "Xi" => 'Ξ',
        "Pi" => 'Π',
        "Sigma" => 'Σ',
        "Upsilon" => 'Υ',
        "Phi" => 'Φ',
        "Psi" => 'Ψ',
        "Omega" => 'Ω',
        "partial" => '∂',
        "nabla" => '∇',
        "infty" => '∞',
        "cdot" => '⋅',
        "times" => '×',
        "div" => '÷',
        "pm" => '±',
        "mp" => '∓',
        "approx" => '≈',
        "neq" | "ne" => '≠',
        "le" | "leq" => '≤',
        "ge" | "geq" => '≥',
        "to" | "rightarrow" => '→',
        "leftarrow" | "gets" => '←',
        "Rightarrow" => '⇒',
        "Leftarrow" => '⇐',
        "Leftrightarrow" => '⇔',
        "implies" | "Longrightarrow" => '⟹',
        "iff" | "Longleftrightarrow" => '⟺',
        "longrightarrow" => '⟶',
        "mapsto" => '↦',
        "equiv" => '≡',
        "sim" => '∼',
        "simeq" => '≃',
        "propto" => '∝',
        "in" => '∈',
        "ldots" | "dots" => '…',
        "cdots" => '⋯',
        "vdots" => '⋮',
        "ddots" => '⋱',
        "prime" => '′',
        "circ" => '∘',
        "ast" => '∗',
        "star" => '⋆',
        "bullet" => '∙',
        "mid" => '∣',
        "|" => '‖',
        "{" | "lbrace" => '{',
        "}" | "rbrace" => '}',
        "langle" => '⟨',
        "rangle" => '⟩',
        "lvert" | "rvert" | "vert" => '|',
        "ell" => 'ℓ',
        "forall" => '∀',
        "exists" => '∃',
        "emptyset" => '∅',
        "%" => '%',
        "#" => '#',
        "&" => '&',
        "_" => '_',
        "perp" => '⊥',
        "parallel" => '∥',
        "angle" => '∠',
        "triangle" => '△',
        "degree" => '°',
        _ => return None,
    })
}

/// Width in `em` of a TeX horizontal spacing command (`\,`, `\;`, `\!`, `\quad`, `\qquad`).
pub(crate) fn space(name: &str) -> Option<f32> {
    Some(match name {
        "," | "thinspace" => 3.0 / 18.0,
        ":" | ">" | "medspace" => 4.0 / 18.0,
        ";" | "thickspace" => 5.0 / 18.0,
        "!" => -3.0 / 18.0,
        " " => 0.333,
        "quad" => 1.0,
        "qquad" => 2.0,
        _ => return None,
    })
}

/// Size multiplier and atom class of `\big`, `\Big`, `\bigg`, `\Bigg` delimiter commands.
pub(crate) fn big(name: &str) -> Option<(f32, Class)> {
    let (size, rest) = if let Some(r) = name.strip_prefix("Bigg") {
        (3.0, r)
    } else if let Some(r) = name.strip_prefix("bigg") {
        (2.4, r)
    } else if let Some(r) = name.strip_prefix("Big") {
        (1.8, r)
    } else {
        let r = name.strip_prefix("big")?;
        (1.2, r)
    };
    let class = match rest {
        "" => Class::Inner,
        "l" => Class::Open,
        "r" => Class::Close,
        "m" => Class::Rel,
        _ => return None,
    };
    Some((size, class))
}

/// Map `c` into the Unicode Mathematical Alphanumeric Symbols block (`U+1D400..U+1D7FF`).
pub(crate) fn map_char(c: char, v: Variant) -> char {
    let off = |base: u32, from: char| char::from_u32(base + (c as u32 - from as u32)).unwrap_or(c);
    match v {
        Variant::Italic => match c {
            'h' => 'ℎ',
            'a'..='z' => off(0x1D44E, 'a'),
            'A'..='Z' => off(0x1D434, 'A'),
            'α'..='ω' => off(0x1D6FC, 'α'),
            'ϵ' => '𝜖',
            'ϑ' => '𝜗',
            'ϕ' => '𝜙',
            'ϖ' => '𝜛',
            'ϱ' => '𝜚',
            '∂' => '𝜕',
            _ => c,
        },
        Variant::Bold => match c {
            'a'..='z' => off(0x1D41A, 'a'),
            'A'..='Z' => off(0x1D400, 'A'),
            '0'..='9' => off(0x1D7CE, '0'),
            'Α'..='Ω' => off(0x1D6A8, 'Α'),
            'α'..='ω' => off(0x1D6C2, 'α'),
            _ => c,
        },
        Variant::BoldItalic => match c {
            'a'..='z' => off(0x1D482, 'a'),
            'A'..='Z' => off(0x1D468, 'A'),
            'α'..='ω' => off(0x1D736, 'α'),
            _ => c,
        },
        Variant::Upright => c,
    }
}

/// Knuth atom class of a single character.
pub(crate) fn class_of(c: char) -> Class {
    match c {
        '+' | '−' | '×' | '⋅' | '±' | '∓' | '∗' | '∘' | '∧' | '∨' | '∩' | '∪' | '⊗' | '⊕' | '÷'
        | '∙' | '⋆' => Class::Bin,
        '=' | '<' | '>' | '≈' | '≠' | '≤' | '≥' | '→' | '←' | '↦' | '⇒' | '⇐' | '⇔' | '⟹' | '⟺'
        | '⟶' | '≡' | '∼' | '≃' | '∝' | ':' | '∈' | '∣' | '⊥' | '∥' => Class::Rel,
        '(' | '[' | '{' | '⟨' => Class::Open,
        ')' | ']' | '}' | '⟩' | '!' | '?' => Class::Close,
        ',' | ';' => Class::Punct,
        '⋯' | '…' => Class::Inner,
        _ => Class::Ord,
    }
}

/// Knuth inter-atom spacing code (`0` none, `1` thin `3mu`, `2` med `4mu`, `3` thick `5mu`; negative suppressed in scripts).
pub(crate) fn spacing(a: Class, b: Class) -> i8 {
    use Class::*;
    let row: [i8; 8] = match a {
        Ord => [0, 1, -2, -3, 0, 0, 0, -1],
        Op => [1, 1, 0, -3, 0, 0, 0, -1],
        Bin => [-2, -2, 0, 0, -2, 0, 0, -2],
        Rel => [-3, -3, 0, 0, -3, 0, 0, -3],
        Open => [0; 8],
        Close => [0, 1, -2, -3, 0, 0, 0, -1],
        Punct => [-1, -1, 0, -1, -1, -1, -1, -1],
        Inner => [-1, 1, -2, -3, -1, 0, -1, -1],
    };
    let i = match b {
        Ord => 0,
        Op => 1,
        Bin => 2,
        Rel => 3,
        Open => 4,
        Close => 5,
        Punct => 6,
        Inner => 7,
    };
    row[i]
}
