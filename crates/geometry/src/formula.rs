//! Keep the original lightweight parser for exact compatibility with old
//! drawings. New LaTeX objects additionally store verified typeset outlines.
pub(crate) mod tex;
use super::*;
use std::{iter::Peekable, str::Chars};

fn syntax(msg: &str) -> V {
    error("MATH_SYNTAX", msg)
}
fn symbol(cmd: &str) -> Result<char> {
    Ok(match cmd {
        "alpha" => 'α',
        "beta" => 'β',
        "gamma" => 'γ',
        "theta" => 'θ',
        "mu" => 'μ',
        "sigma" => 'σ',
        "Sigma" => 'Σ',
        "Delta" => 'Δ',
        "pi" => 'π',
        "lambda" => 'λ',
        "sum" => '∑',
        "times" => '×',
        "cdot" => '·',
        "pm" => '±',
        "le" => '≤',
        "ge" => '≥',
        "infty" => '∞',
        "rightarrow" => '→',
        _ => return Err(syntax(&format!("暂不支持该公式命令 {cmd}"))),
    })
}
#[derive(Default)]
struct Group {
    parts: Vec<V>,
    width: f64,
}
impl Group {
    fn add(&mut self, sub: Group, dx: f64, dy: f64) {
        for mut part in sub.parts {
            part["x"] = (real(&part["x"]) + dx).into();
            part["y"] = (real(&part["y"]) + dy).into();
            self.parts.push(part);
        }
    }
}
struct Parser<'a> {
    input: Peekable<Chars<'a>>,
    fill: &'a str,
}
impl Parser<'_> {
    fn sub(&mut self, s: f64, depth: u8) -> Result<Group> {
        if self.input.peek().is_none() {
            return Err(syntax("公式缺少参数"));
        }
        let bracket = self.input.next_if_eq(&'{').is_some();
        self.group(s, depth + 1, !bracket)
    }
    fn group(&mut self, s: f64, depth: u8, single: bool) -> Result<Group> {
        if depth >= 7 {
            return Err(syntax("公式嵌套过深"));
        }
        let mut g = Group::default();
        while let Some(mut c) = self.input.next_if(|c| *c != '}') {
            match c {
                '^' | '_' => {
                    let a = self.sub(s * 0.68, depth)?;
                    let mut width = a.width;
                    g.add(a, g.width, if c == '^' { -s * 0.49 } else { s * 0.31 });
                    let opposite = if c == '^' { '_' } else { '^' };
                    if self.input.next_if_eq(&opposite).is_some() {
                        let b = self.sub(s * 0.68, depth)?;
                        width = width.max(b.width);
                        g.add(b, g.width, if c == '^' { s * 0.31 } else { -s * 0.49 });
                    }
                    g.width += width;
                }
                '{' => {
                    let a = self.group(s, depth + 1, false)?;
                    let w = a.width;
                    g.add(a, g.width, 0.);
                    g.width += w;
                }
                _ => {
                    if c == '\\' {
                        let mut cmd = String::new();
                        while let Some(letter) = self.input.next_if(char::is_ascii_alphabetic) {
                            cmd.push(letter)
                        }
                        if cmd == "frac" {
                            let a = self.sub(s * 0.78, depth)?;
                            let b = self.sub(s * 0.78, depth)?;
                            let w = a.width.max(b.width) + s * 0.38;
                            let ax = g.width + (w - a.width) / 2.;
                            let bx = g.width + (w - b.width) / 2.;
                            g.add(a, ax, -s * 0.53);
                            g.add(b, bx, s * 0.59);
                            g.parts.push(json!({"kind":"rect","x":g.width,"y":-s*0.28,"w":w,"h":s*0.05,"fill":self.fill}));
                            g.width += w + s * 0.13;
                            if single {
                                break;
                            }
                            continue;
                        }
                        c = symbol(&cmd)?;
                    }
                    if c == '-' {
                        c = '−'
                    }
                    g.parts.push(json!({"kind":"text","x":g.width,"y":0,"text":c,"size":s,"italic":c.is_ascii_alphabetic(),"fill":self.fill,"anchor":"start"}));
                    g.width += s * match c {
                        'i' | 'l' | '.' | ',' | ' ' => 0.31,
                        'M' | 'W' | '∑' => 0.99,
                        _ if c as u32 > 255 => 1.,
                        _ => 0.63,
                    };
                }
            }
            if single {
                break;
            }
        }
        if !single && depth > 0 && self.input.next() != Some('}') {
            return Err(syntax("公式括号不匹配"));
        }
        if g.parts.is_empty() || g.parts.len() >= 400 {
            return Err(syntax("公式为空或过长"));
        }
        Ok(g)
    }
}
pub fn formula(source: &str, x: f64, y: f64, size: f64, fill: &str) -> Result<Vec<V>> {
    let mut parser = Parser {
        input: source.chars().peekable(),
        fill,
    };
    let mut group = parser.group(size, 0, false)?;
    if parser.input.next().is_some() {
        return Err(syntax("公式括号不匹配"));
    }
    for p in &mut group.parts {
        p["x"] = number(round(x + real(&p["x"]) - group.width / 2.));
        p["y"] = number(round(y + real(&p["y"])));
    }
    Ok(group.parts)
}
