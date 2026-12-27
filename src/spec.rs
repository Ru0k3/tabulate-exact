//! Python-style format-spec subset used by `floatfmt` / `intfmt`.
//!
//! Supported: `[[fill]align][sign][#][0][width][grouping][.precision][type]`
//! with align `< > ^ =`, sign `+ - space`, grouping `,` or `_`, and types
//! `f F e E g G %` for floats, `d b o x X c` (plus the float types) for ints.
//! This mirrors what Python's `format(value, spec)` accepts for the specs
//! tabulate users actually pass (`.2f`, `,.2f`, `.1%`, `08.2f`, `,` ...).
//!
//! Width and precision are capped at [`MAX_WIDTH`]/[`MAX_PRECISION`]
//! (10,000 each): larger values are an error, not a huge allocation.
//! Python accepts far larger specs; the cap is a deliberate DoS guard.

/// Largest accepted format-spec width.
pub const MAX_WIDTH: usize = 10_000;
/// Largest accepted format-spec precision.
pub const MAX_PRECISION: usize = 10_000;

#[derive(Debug, Clone, PartialEq)]
pub struct Spec {
    pub fill: char,
    pub align: Option<char>,
    pub sign: Option<char>,
    pub alt: bool,
    pub zero_pad: bool,
    pub width: usize,
    pub grouping: Option<char>,
    pub precision: Option<usize>,
    pub ty: Option<char>,
}

impl Default for Spec {
    fn default() -> Self {
        Spec {
            fill: ' ',
            align: None,
            sign: None,
            alt: false,
            zero_pad: false,
            width: 0,
            grouping: None,
            precision: None,
            ty: None,
        }
    }
}

pub fn parse_spec(s: &str) -> Result<Spec, String> {
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0usize;
    let mut spec = Spec::default();
    // [[fill]align]
    if chars.len() >= 2 && matches!(chars[1], '<' | '>' | '^' | '=') {
        spec.fill = chars[0];
        spec.align = Some(chars[1]);
        i = 2;
    } else if !chars.is_empty() && matches!(chars[0], '<' | '>' | '^' | '=') {
        spec.align = Some(chars[0]);
        i = 1;
    }
    // [sign]
    if i < chars.len() && matches!(chars[i], '+' | '-' | ' ') {
        spec.sign = Some(chars[i]);
        i += 1;
    }
    // [#]
    if i < chars.len() && chars[i] == '#' {
        spec.alt = true;
        i += 1;
    }
    // [0] zero pad (only when followed by width digits or end handled below)
    if i < chars.len() && chars[i] == '0' {
        // A lone "0" is width 0 in Python for numbers? format(5,"0") == "5"
        // via zero-pad with width 0. Treat as zero_pad flag either way.
        spec.zero_pad = true;
        i += 1;
    }
    // [width]
    let start = i;
    while i < chars.len() && chars[i].is_ascii_digit() {
        i += 1;
    }
    if i > start {
        spec.width = chars[start..i]
            .iter()
            .collect::<String>()
            .parse()
            .map_err(|_| format!("bad width in format spec {s:?}"))?;
        if spec.width > MAX_WIDTH {
            return Err(format!(
                "width {} in format spec {s:?} exceeds maximum {MAX_WIDTH}",
                spec.width
            ));
        }
    }
    // [grouping]
    if i < chars.len() && matches!(chars[i], ',' | '_') {
        spec.grouping = Some(chars[i]);
        i += 1;
    }
    // [.precision]
    if i < chars.len() && chars[i] == '.' {
        i += 1;
        let start = i;
        while i < chars.len() && chars[i].is_ascii_digit() {
            i += 1;
        }
        if i == start {
            return Err(format!("missing precision in format spec {s:?}"));
        }
        let precision: usize = chars[start..i]
            .iter()
            .collect::<String>()
            .parse()
            .map_err(|_| format!("bad precision in format spec {s:?}"))?;
        if precision > MAX_PRECISION {
            return Err(format!(
                "precision {precision} in format spec {s:?} exceeds maximum {MAX_PRECISION}"
            ));
        }
        spec.precision = Some(precision);
    }
    // [type]
    if i < chars.len() {
        spec.ty = Some(chars[i]);
        i += 1;
    }
    if i != chars.len() {
        return Err(format!("invalid format spec {s:?}"));
    }
    Ok(spec)
}

fn group_digits(int_part: &str, sep: char, size: usize) -> String {
    let digits: Vec<char> = int_part.chars().collect();
    if digits.len() <= size {
        return int_part.to_string();
    }
    let first = digits.len() % size;
    let mut out = String::new();
    for (idx, c) in digits.iter().enumerate() {
        if idx > 0 && idx >= first && (idx - first) % size == 0 {
            out.push(sep);
        }
        out.push(*c);
    }
    out
}

/// Group the integer part of `body` (before `.`, exponent or `%`).
/// Non-digit integer parts (`inf`, `nan`) are left alone, like Python.
fn apply_grouping(body: &str, grouping: Option<(char, usize)>) -> String {
    let Some((sep, size)) = grouping else {
        return body.to_string();
    };
    let split = body.find(['.', 'e', 'E', '%']).unwrap_or(body.len());
    let (int_part, rest) = body.split_at(split);
    // Decimal bodies group digits; hex/octal/binary (size 4) group hex
    // digits. `inf`/`nan` never group.
    let groupable = !int_part.is_empty()
        && if size == 4 {
            int_part.chars().all(|c| c.is_ascii_hexdigit())
        } else {
            int_part.chars().all(|c| c.is_ascii_digit())
        };
    if groupable {
        format!("{}{}", group_digits(int_part, sep, size), rest)
    } else {
        body.to_string()
    }
}

/// Pad `sign + prefix + body` to spec width. `body` is ungrouped;
/// `grouping` is `(separator, group size)`. Zero padding (the `0` flag or
/// an explicit `0=` fill) pads first and groups afterwards, matching
/// Python: `format(5, "08,") == "0,000,005"`.
fn finish(
    spec: &Spec,
    negative: bool,
    prefix: &str,
    body: &str,
    grouping: Option<(char, usize)>,
) -> String {
    let sign = if negative {
        "-"
    } else {
        match spec.sign {
            Some('+') => "+",
            Some(' ') => " ",
            _ => "",
        }
    };
    let zero_pad =
        (spec.zero_pad && spec.align.is_none()) || (spec.align == Some('=') && spec.fill == '0');
    if zero_pad {
        // Python pads with the fewest zeros that make the *grouped*
        // result reach the width: format(5, "08,") == "0,000,005"
        // (9 chars), format(1234567, "013,") == "0,001,234,567" (13).
        let base_len = sign.chars().count() + prefix.chars().count() + body.chars().count();
        let int_len = body.find(['.', 'e', 'E', '%']).unwrap_or(body.len());
        let groupable = grouping.is_some()
            && int_len > 0
            && body[..int_len].chars().all(|c| c.is_ascii_hexdigit());
        let mut zeros = 0;
        while base_len + zeros < spec.width {
            let separators = match grouping {
                Some((_, size)) if groupable => (int_len + zeros - 1) / size,
                _ => 0,
            };
            if base_len + zeros + separators >= spec.width {
                break;
            }
            zeros += 1;
        }
        let padded = format!("{}{body}", "0".repeat(zeros));
        return format!("{sign}{prefix}{}", apply_grouping(&padded, grouping));
    }
    let core = format!("{sign}{prefix}{}", apply_grouping(body, grouping));
    let core_len = core.chars().count();
    if core_len >= spec.width {
        return core;
    }
    let pad = spec.width - core_len;
    let align = spec.align.unwrap_or('>');
    match align {
        '<' => format!("{core}{}", spec.fill.to_string().repeat(pad)),
        '^' => {
            let left = pad / 2;
            let right = pad - left;
            format!(
                "{}{core}{}",
                spec.fill.to_string().repeat(left),
                spec.fill.to_string().repeat(right)
            )
        }
        '=' => format!(
            "{sign}{prefix}{}{}",
            spec.fill.to_string().repeat(pad),
            apply_grouping(body, grouping)
        ),
        _ => format!("{}{core}", spec.fill.to_string().repeat(pad)),
    }
}

fn strip_g_zeros(s: &str, alt: bool) -> String {
    if alt {
        return s.to_string();
    }
    // Split mantissa / exponent.
    let (mant, exp) = match s.find(['e', 'E']) {
        Some(p) => (&s[..p], &s[p..]),
        None => (s, ""),
    };
    let mant = if mant.contains('.') {
        mant.trim_end_matches('0').trim_end_matches('.')
    } else {
        mant
    };
    format!("{mant}{exp}")
}

/// Format with Python `g` semantics at the given precision (significant digits).
fn format_g(abs: f64, prec: usize, alt: bool, upper: bool) -> String {
    let prec = if prec == 0 { 1 } else { prec };
    if abs == 0.0 {
        let body = if alt {
            format!("0.{}", "0".repeat(prec - 1))
        } else {
            "0".to_string()
        };
        return body;
    }
    // Exponent from scientific notation with prec-1 decimals.
    let sci = format!("{:.*e}", prec - 1, abs);
    let exp: i32 = sci
        .split('e')
        .nth(1)
        .and_then(|e| e.parse().ok())
        .unwrap_or(0);
    let body = if exp < -4 || exp >= prec as i32 {
        // scientific, exponent at least two digits
        let (mant, _) = sci.split_once('e').unwrap();
        let mut mant = strip_g_zeros(mant, alt).to_string();
        if alt && !mant.contains('.') {
            // Python "#.0g" keeps the point: format(12345.0, "#.0g") == "1.e+04"
            mant.push('.');
        }
        let e = if upper { 'E' } else { 'e' };
        format!("{mant}{e}{exp:+03}")
    } else {
        let decimals = (prec as i32 - 1 - exp).max(0) as usize;
        let fixed = format!("{:.*}", decimals, abs);
        let mut body = strip_g_zeros(&fixed, alt).to_string();
        if alt && !body.contains('.') {
            // format(1.0, "#.0g") == "1."
            body.push('.');
        }
        body
    };
    body
}

/// Python `repr(float)` body (empty format type, no precision):
/// shortest round-trip, `.0` for integral values, `e±NN` exponents.
fn format_repr(abs: f64) -> String {
    let s = format!("{abs:?}");
    match s.split_once('e') {
        Some((mant, exp)) => {
            let exp: i32 = exp.parse().unwrap_or(0);
            format!("{mant}e{exp:+03}")
        }
        None => s,
    }
}

/// Empty format type with a precision: like `g`, but the fixed/scientific
/// switch is at `exp >= prec - 1` and fixed form keeps at least `.0`
/// (`format(10.0, ".2") == "1e+01"`, `format(1.0, ".2") == "1.0"`).
fn format_empty_prec(abs: f64, prec: usize) -> String {
    let prec = prec.max(1);
    if abs == 0.0 {
        return if prec == 1 {
            "0e+00".to_string()
        } else {
            "0.0".to_string()
        };
    }
    let sci = format!("{:.*e}", prec - 1, abs);
    let exp: i32 = sci
        .split('e')
        .nth(1)
        .and_then(|e| e.parse().ok())
        .unwrap_or(0);
    if exp < -4 || exp >= prec as i32 - 1 {
        let (mant, _) = sci.split_once('e').unwrap();
        let mant = strip_g_zeros(mant, false);
        format!("{mant}e{exp:+03}")
    } else {
        let decimals = (prec as i32 - 1 - exp).max(0) as usize;
        let fixed = format!("{:.*}", decimals, abs);
        let body = strip_g_zeros(&fixed, false);
        if body.contains('.') {
            body.to_string()
        } else {
            format!("{body}.0")
        }
    }
}

fn format_e(abs: f64, prec: usize, alt: bool, upper: bool) -> String {
    let sci = format!("{:.*e}", prec, abs);
    let (mant, exp_s) = sci.split_once('e').unwrap();
    let exp: i32 = exp_s.parse().unwrap_or(0);
    let mant = if alt && !mant.contains('.') {
        format!("{mant}.")
    } else {
        mant.to_string()
    };
    let e = if upper { 'E' } else { 'e' };
    format!("{mant}{e}{exp:+03}")
}

pub fn format_float(value: f64, spec_str: &str) -> Result<String, String> {
    let spec = parse_spec(spec_str)?;
    // `n` is locale-aware `g` in Python; this crate has no locale, so it
    // formats like `g` with no grouping (the C-locale behaviour).
    if spec.ty == Some('n') {
        if let Some(sep) = spec.grouping {
            return Err(format!(
                "cannot specify {sep:?} with 'n' in format spec {spec_str:?}"
            ));
        }
    }
    if let Some(ty) = spec.ty {
        if !matches!(ty, 'f' | 'F' | 'e' | 'E' | 'g' | 'G' | '%' | 'n') {
            return Err(format!("unknown float format type {ty:?} in {spec_str:?}"));
        }
    }
    let ty = spec.ty.unwrap_or('g');
    let upper = ty.is_ascii_uppercase();
    let grouping = spec.grouping.map(|sep| (sep, 3));
    if value.is_nan() {
        let body = if upper { "NAN" } else { "nan" };
        // Python keeps the sign of nan only via explicit sign options.
        return Ok(finish(&spec, false, "", body, grouping));
    }
    if value.is_infinite() {
        let body = if upper { "INF" } else { "inf" };
        return Ok(finish(&spec, value < 0.0, "", body, grouping));
    }
    let negative = value.is_sign_negative();
    let abs = value.abs();
    let body = match spec.ty {
        // Empty type: repr, or the precision variant of it.
        None => match spec.precision {
            None => format_repr(abs),
            Some(prec) => format_empty_prec(abs, prec),
        },
        Some('f' | 'F') => {
            let prec = spec.precision.unwrap_or(6);
            let mut b = format!("{:.*}", prec, abs);
            if spec.alt && !b.contains('.') {
                b.push('.');
            }
            b
        }
        Some('e' | 'E') => format_e(abs, spec.precision.unwrap_or(6), spec.alt, upper),
        Some('%') => {
            let prec = spec.precision.unwrap_or(6);
            let mut b = format!("{:.*}", prec, abs * 100.0);
            if spec.alt && !b.contains('.') {
                b.push('.');
            }
            format!("{b}%")
        }
        // g, G and n.
        _ => format_g(abs, spec.precision.unwrap_or(6), spec.alt, upper),
    };
    Ok(finish(&spec, negative, "", &body, grouping))
}

pub fn format_int(value: i128, spec_str: &str) -> Result<String, String> {
    let spec = parse_spec(spec_str)?;
    match spec.ty {
        Some('f' | 'F' | 'e' | 'E' | 'g' | 'G' | '%') => {
            return format_float(value as f64, spec_str);
        }
        Some('d' | 'b' | 'o' | 'x' | 'X' | 'c' | 'n') | None => {}
        Some(ty) => return Err(format!("unknown int format type {ty:?} in {spec_str:?}")),
    }
    let ty = spec.ty.unwrap_or('d');
    if spec.precision.is_some() {
        return Err(format!("precision not allowed for int type {ty:?}"));
    }
    if ty == 'n' {
        if let Some(sep) = spec.grouping {
            return Err(format!(
                "cannot specify {sep:?} with 'n' in format spec {spec_str:?}"
            ));
        }
    }
    if spec.grouping == Some(',') && matches!(ty, 'b' | 'o' | 'x' | 'X') {
        return Err(format!(
            "cannot specify ',' with {ty:?} in format spec {spec_str:?}"
        ));
    }
    if ty == 'c' {
        if spec.alt {
            return Err("alternate form (#) not allowed with int type 'c'".to_string());
        }
        if spec.sign.is_some() {
            return Err("sign not allowed with int type 'c'".to_string());
        }
        let ch = u32::try_from(value)
            .ok()
            .and_then(char::from_u32)
            .ok_or_else(|| format!("int {value} is not a valid char"))?;
        return Ok(finish(&spec, false, "", &ch.to_string(), None));
    }
    let negative = value < 0;
    let abs = value.unsigned_abs();
    let (digits, prefix) = match ty {
        'b' => (format!("{abs:b}"), if spec.alt { "0b" } else { "" }),
        'o' => (format!("{abs:o}"), if spec.alt { "0o" } else { "" }),
        'x' => (format!("{abs:x}"), if spec.alt { "0x" } else { "" }),
        'X' => (format!("{abs:X}"), if spec.alt { "0X" } else { "" }),
        _ => (abs.to_string(), ""),
    };
    // `n` groups by locale in Python; no locale here, so no grouping
    // (C-locale behaviour). Binary/octal/hex group in fours with `_`.
    let grouping = match (ty, spec.grouping) {
        ('d', Some(sep)) => Some((sep, 3)),
        ('b' | 'o' | 'x' | 'X', Some('_')) => Some(('_', 4)),
        _ => None,
    };
    Ok(finish(&spec, negative, prefix, &digits, grouping))
}
