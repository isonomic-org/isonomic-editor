// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Equations set as text: TeX source turned into Unicode a view can
//! draw with its text runs. Greek letters, operators, relations and
//! arrows become their symbols, superscripts and subscripts their small
//! forms where Unicode has them, fractions and roots a slash and a root
//! sign. What is not understood is kept as written, so nothing is lost.

/// Groups nested deeper than this are written as their source.
const MOST_DEPTH: usize = 32;

/// The equation `tex` set as Unicode text. Total: any input gives text.
pub fn typeset_tex(tex: &str) -> String {
    let chars: Vec<char> = tex.chars().collect();
    let mut at = 0;
    let out = group(&chars, &mut at, 0, false);
    collapse_spaces(&out)
}

fn collapse_spaces(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        if ch == ' ' && (out.is_empty() || out.ends_with([' ', '\n'])) {
            continue;
        }
        out.push(ch);
    }
    out.trim_end().to_owned()
}

/// Sets characters from `at` to the end, or to the `}` that closes the
/// group when `closed`, which it steps past.
fn group(chars: &[char], at: &mut usize, depth: usize, closed: bool) -> String {
    let mut out = String::new();
    while let Some(&ch) = chars.get(*at) {
        *at += 1;
        match ch {
            '}' if closed => return out,
            '{' => out.push_str(&argument_from_brace(chars, at, depth)),
            '\\' => out.push_str(&command(chars, at, depth)),
            '^' | '_' => {
                let arg = argument(chars, at, depth);
                out.push_str(&script(&arg, ch == '^'));
            }
            '&' | '~' => out.push(' '),
            // Binary operators and relations stand apart, as set in TeX.
            '+' | '-' | '=' | '<' | '>' => {
                out.push(' ');
                out.push(ch);
                out.push(' ');
            }
            '\n' | '\t' | '\r' => out.push(' '),
            other => out.push(other),
        }
    }
    out
}

/// A group whose `{` was just read.
fn argument_from_brace(chars: &[char], at: &mut usize, depth: usize) -> String {
    if depth >= MOST_DEPTH {
        // Too deep: the rest of the group as written.
        let start = *at;
        let mut open = 1usize;
        while let Some(&ch) = chars.get(*at) {
            *at += 1;
            match ch {
                '{' => open += 1,
                '}' => {
                    open -= 1;
                    if open == 0 {
                        return chars[start..*at - 1].iter().collect();
                    }
                }
                _ => {}
            }
        }
        return chars[start..].iter().collect();
    }
    group(chars, at, depth + 1, true)
}

/// The argument of a command or script: a group, a command, or one
/// character. Spaces before it are skipped.
fn argument(chars: &[char], at: &mut usize, depth: usize) -> String {
    while chars.get(*at) == Some(&' ') {
        *at += 1;
    }
    if depth >= MOST_DEPTH {
        // Too deep: one character as written.
        let ch = chars.get(*at).map(char::to_string).unwrap_or_default();
        *at += usize::from(!ch.is_empty());
        return ch;
    }
    match chars.get(*at) {
        Some('{') => {
            *at += 1;
            argument_from_brace(chars, at, depth)
        }
        Some('\\') => {
            *at += 1;
            command(chars, at, depth)
        }
        Some(&ch) => {
            *at += 1;
            ch.to_string()
        }
        None => String::new(),
    }
}

/// A command whose `\` was just read.
fn command(chars: &[char], at: &mut usize, depth: usize) -> String {
    let start = *at;
    while chars.get(*at).is_some_and(|ch| ch.is_ascii_alphabetic()) {
        *at += 1;
    }
    if *at == start {
        // A one-character command: a space, an escaped symbol or a break.
        let Some(&ch) = chars.get(*at) else { return "\\".into() };
        *at += 1;
        return match ch {
            ',' | ':' | ';' | ' ' | '!' => " ".into(),
            '\\' => "\n".into(),
            '{' | '}' | '$' | '%' | '&' | '#' | '_' => ch.to_string(),
            other => format!("\\{other}"),
        };
    }
    let name: String = chars[start..*at].iter().collect();
    match name.as_str() {
        "frac" | "dfrac" | "tfrac" => {
            let top = argument(chars, at, depth + 1);
            let bottom = argument(chars, at, depth + 1);
            format!("{}/{}", wrap(&top), wrap(&bottom))
        }
        "sqrt" => {
            let index = optional(chars, at);
            let body = argument(chars, at, depth + 1);
            let root = match index.as_deref() {
                Some("3") => '∛',
                Some("4") => '∜',
                _ => '√',
            };
            format!("{root}{}", wrap(&body))
        }
        "text" | "textrm" | "mathrm" | "mathbf" | "mathit" | "mathsf" | "mathtt"
        | "operatorname" | "textbf" | "textit" | "boldsymbol" | "mathcal" | "mathbb" | "mbox" => {
            let body = argument(chars, at, depth + 1);
            match name.as_str() {
                "mathbb" => body.chars().map(double_struck).collect(),
                _ => body,
            }
        }
        "left" | "right" | "big" | "Big" | "bigg" | "Bigg" | "displaystyle" | "limits" => {
            String::new()
        }
        "quad" | "qquad" => "  ".into(),
        "overline" | "bar" => format!("{}\u{0305}", argument(chars, at, depth + 1)),
        "hat" => format!("{}\u{0302}", argument(chars, at, depth + 1)),
        "vec" => format!("{}\u{20D7}", argument(chars, at, depth + 1)),
        "dot" => format!("{}\u{0307}", argument(chars, at, depth + 1)),
        "tilde" => format!("{}\u{0303}", argument(chars, at, depth + 1)),
        "begin" | "end" => {
            // An environment's name is not drawn.
            argument(chars, at, depth + 1);
            String::new()
        }
        other => match symbol(other) {
            // Operators and relations stand apart from what is around them.
            Some(symbol) if spaced(other) => format!(" {symbol} "),
            Some(symbol) => symbol.to_owned(),
            None if function(other) => other.to_owned(),
            None => format!("\\{other}"),
        },
    }
}

/// An optional `[...]` argument, as written.
fn optional(chars: &[char], at: &mut usize) -> Option<String> {
    if chars.get(*at) != Some(&'[') {
        return None;
    }
    let end = chars[*at..].iter().position(|ch| *ch == ']')? + *at;
    let inner = chars[*at + 1..end].iter().collect();
    *at = end + 1;
    Some(inner)
}

/// Text in parentheses when it is more than one symbol.
fn wrap(text: &str) -> String {
    let text = text.trim();
    let simple = text.chars().count() <= 1
        || text.chars().all(|ch| ch.is_alphanumeric() || ch == '.')
        || (text.starts_with('(') && text.ends_with(')'));
    if simple { text.to_owned() } else { format!("({text})") }
}

/// A superscript or subscript: small forms when every character has
/// one, else the marker and the text in parentheses.
fn script(text: &str, superscript: bool) -> String {
    let text: String = text.chars().filter(|ch| *ch != ' ').collect();
    let text = text.as_str();
    let small: Option<String> = text
        .chars()
        .map(|ch| if superscript { superscript_of(ch) } else { subscript_of(ch) })
        .collect();
    match small {
        Some(small) if !small.is_empty() => small,
        _ => {
            let marker = if superscript { '^' } else { '_' };
            match text.chars().count() {
                1 => format!("{marker}{text}"),
                _ => format!("{marker}({text})"),
            }
        }
    }
}

fn superscript_of(ch: char) -> Option<char> {
    Some(match ch {
        '0' => '⁰',
        '1' => '¹',
        '2' => '²',
        '3' => '³',
        '4' => '⁴',
        '5' => '⁵',
        '6' => '⁶',
        '7' => '⁷',
        '8' => '⁸',
        '9' => '⁹',
        '+' => '⁺',
        '-' | '−' => '⁻',
        '=' => '⁼',
        '(' => '⁽',
        ')' => '⁾',
        'n' => 'ⁿ',
        'i' => 'ⁱ',
        'x' => 'ˣ',
        'y' => 'ʸ',
        'a' => 'ᵃ',
        'b' => 'ᵇ',
        'c' => 'ᶜ',
        'd' => 'ᵈ',
        'e' => 'ᵉ',
        'k' => 'ᵏ',
        'm' => 'ᵐ',
        't' => 'ᵗ',
        'T' => 'ᵀ',
        '′' => '′',
        '*' | '∗' => '*',
        _ => return None,
    })
}

fn subscript_of(ch: char) -> Option<char> {
    Some(match ch {
        '0' => '₀',
        '1' => '₁',
        '2' => '₂',
        '3' => '₃',
        '4' => '₄',
        '5' => '₅',
        '6' => '₆',
        '7' => '₇',
        '8' => '₈',
        '9' => '₉',
        '+' => '₊',
        '-' | '−' => '₋',
        '=' => '₌',
        '(' => '₍',
        ')' => '₎',
        'a' => 'ₐ',
        'e' => 'ₑ',
        'i' => 'ᵢ',
        'j' => 'ⱼ',
        'k' => 'ₖ',
        'm' => 'ₘ',
        'n' => 'ₙ',
        'o' => 'ₒ',
        'p' => 'ₚ',
        'r' => 'ᵣ',
        's' => 'ₛ',
        't' => 'ₜ',
        'x' => 'ₓ',
        _ => return None,
    })
}

fn double_struck(ch: char) -> char {
    match ch {
        'R' => 'ℝ',
        'N' => 'ℕ',
        'Z' => 'ℤ',
        'Q' => 'ℚ',
        'C' => 'ℂ',
        'P' => 'ℙ',
        'H' => 'ℍ',
        other => other,
    }
}

/// Operators and relations, which are set with a space each side.
fn spaced(name: &str) -> bool {
    const NAMES: &[&str] = &[
        "pm",
        "mp",
        "times",
        "div",
        "cdot",
        "leq",
        "le",
        "geq",
        "ge",
        "neq",
        "ne",
        "approx",
        "equiv",
        "sim",
        "simeq",
        "cong",
        "propto",
        "ll",
        "gg",
        "in",
        "notin",
        "ni",
        "subset",
        "supset",
        "subseteq",
        "supseteq",
        "cup",
        "cap",
        "setminus",
        "land",
        "lor",
        "wedge",
        "vee",
        "to",
        "rightarrow",
        "leftarrow",
        "gets",
        "leftrightarrow",
        "Rightarrow",
        "Leftarrow",
        "Leftrightarrow",
        "implies",
        "iff",
        "mapsto",
        "oplus",
        "otimes",
        "mid",
        "perp",
        "parallel",
    ];
    NAMES.contains(&name)
}

/// Function names written upright, as they are.
fn function(name: &str) -> bool {
    const NAMES: &[&str] = &[
        "sin", "cos", "tan", "cot", "sec", "csc", "arcsin", "arccos", "arctan", "sinh", "cosh",
        "tanh", "log", "ln", "lg", "exp", "lim", "max", "min", "sup", "inf", "det", "dim", "gcd",
        "deg", "arg", "ker", "Pr", "mod",
    ];
    NAMES.contains(&name)
}

fn symbol(name: &str) -> Option<&'static str> {
    Some(match name {
        "alpha" => "α",
        "beta" => "β",
        "gamma" => "γ",
        "delta" => "δ",
        "epsilon" => "ϵ",
        "varepsilon" => "ε",
        "zeta" => "ζ",
        "eta" => "η",
        "theta" => "θ",
        "vartheta" => "ϑ",
        "iota" => "ι",
        "kappa" => "κ",
        "lambda" => "λ",
        "mu" => "μ",
        "nu" => "ν",
        "xi" => "ξ",
        "pi" => "π",
        "varpi" => "ϖ",
        "rho" => "ρ",
        "varrho" => "ϱ",
        "sigma" => "σ",
        "varsigma" => "ς",
        "tau" => "τ",
        "upsilon" => "υ",
        "phi" => "ϕ",
        "varphi" => "φ",
        "chi" => "χ",
        "psi" => "ψ",
        "omega" => "ω",
        "Gamma" => "Γ",
        "Delta" => "Δ",
        "Theta" => "Θ",
        "Lambda" => "Λ",
        "Xi" => "Ξ",
        "Pi" => "Π",
        "Sigma" => "Σ",
        "Upsilon" => "Υ",
        "Phi" => "Φ",
        "Psi" => "Ψ",
        "Omega" => "Ω",
        "sum" => "∑",
        "prod" => "∏",
        "coprod" => "∐",
        "int" => "∫",
        "iint" => "∬",
        "iiint" => "∭",
        "oint" => "∮",
        "partial" => "∂",
        "nabla" => "∇",
        "infty" => "∞",
        "pm" => "±",
        "mp" => "∓",
        "times" => "×",
        "div" => "÷",
        "cdot" => "·",
        "cdots" => "⋯",
        "ldots" | "dots" => "…",
        "vdots" => "⋮",
        "ddots" => "⋱",
        "ast" => "∗",
        "star" => "⋆",
        "circ" => "∘",
        "bullet" => "∙",
        "oplus" => "⊕",
        "otimes" => "⊗",
        "leq" | "le" => "≤",
        "geq" | "ge" => "≥",
        "neq" | "ne" => "≠",
        "approx" => "≈",
        "equiv" => "≡",
        "sim" => "∼",
        "simeq" => "≃",
        "cong" => "≅",
        "propto" => "∝",
        "ll" => "≪",
        "gg" => "≫",
        "in" => "∈",
        "notin" => "∉",
        "ni" => "∋",
        "subset" => "⊂",
        "supset" => "⊃",
        "subseteq" => "⊆",
        "supseteq" => "⊇",
        "cup" => "∪",
        "cap" => "∩",
        "bigcup" => "⋃",
        "bigcap" => "⋂",
        "emptyset" | "varnothing" => "∅",
        "setminus" => "∖",
        "forall" => "∀",
        "exists" => "∃",
        "nexists" => "∄",
        "neg" | "lnot" => "¬",
        "land" | "wedge" => "∧",
        "lor" | "vee" => "∨",
        "to" | "rightarrow" => "→",
        "leftarrow" | "gets" => "←",
        "leftrightarrow" => "↔",
        "Rightarrow" | "implies" => "⇒",
        "Leftarrow" => "⇐",
        "Leftrightarrow" | "iff" => "⇔",
        "mapsto" => "↦",
        "uparrow" => "↑",
        "downarrow" => "↓",
        "langle" => "⟨",
        "rangle" => "⟩",
        "lfloor" => "⌊",
        "rfloor" => "⌋",
        "lceil" => "⌈",
        "rceil" => "⌉",
        "vert" | "mid" => "|",
        "Vert" | "|" => "‖",
        "perp" => "⊥",
        "parallel" => "∥",
        "angle" => "∠",
        "degree" => "°",
        "prime" => "′",
        "hbar" => "ℏ",
        "ell" => "ℓ",
        "Re" => "ℜ",
        "Im" => "ℑ",
        "aleph" => "ℵ",
        "therefore" => "∴",
        "because" => "∵",
        "lbrace" => "{",
        "rbrace" => "}",
        "cdotp" => "·",
        "colon" => ":",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::typeset_tex;

    #[test]
    fn common_equations_are_set_as_unicode() {
        assert_eq!(typeset_tex("E = mc^2"), "E = mc²");
        assert_eq!(typeset_tex(r"\alpha + \beta \leq \gamma"), "α + β ≤ γ");
        assert_eq!(typeset_tex(r"x_{i+1} = x_i^{n}"), "xᵢ₊₁ = xᵢⁿ");
        assert_eq!(typeset_tex(r"\frac{a+b}{2}"), "(a + b)/2");
        assert_eq!(typeset_tex(r"\sqrt{x^2 + y^2}"), "√(x² + y²)");
        assert_eq!(typeset_tex(r"\sum_{k=1}^{n} k"), "∑ₖ₌₁ⁿ k");
        assert_eq!(typeset_tex(r"\int_0^\infty e^{-x} dx"), "∫₀^∞ e⁻ˣ dx");
        assert_eq!(typeset_tex(r"\mathbb{R}^n \to \mathbb{R}"), "ℝⁿ → ℝ");
        assert_eq!(typeset_tex(r"\sin\theta \cdot \cos\theta"), "sinθ · cosθ");
        assert_eq!(typeset_tex(r"\text{area} = \pi r^2"), "area = π r²");
    }

    #[test]
    fn what_is_not_understood_is_kept_and_nothing_panics() {
        assert_eq!(typeset_tex(r"\unknown{x}"), r"\unknownx");
        assert_eq!(typeset_tex("a^{b"), "aᵇ");
        assert_eq!(typeset_tex("}{"), "}");
        assert_eq!(typeset_tex(r"\frac"), "/");
        assert_eq!(typeset_tex("x^{Q}"), "x^Q");
        for source in ["\\", "^", "_", "{", r"\sqrt[", r"\begin", "x^^^", "\\\\"] {
            let _ = typeset_tex(source);
        }
        let deep = format!("{}x{}", "{".repeat(10_000), "}".repeat(10_000));
        assert!(typeset_tex(&deep).contains('x'));
        let scripts = "x^".repeat(10_000);
        let _ = typeset_tex(&scripts);
        let _ = typeset_tex(&r"\sqrt".repeat(10_000));
        let _ = typeset_tex(&r"\frac{".repeat(10_000));
    }
}
