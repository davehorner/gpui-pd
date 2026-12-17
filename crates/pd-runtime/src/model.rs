use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Old Pd documents sometimes contain Latin-1 comments. Decode at the host
/// boundary while leaving the original file bytes untouched until an explicit save.
pub fn decode_source(bytes:&[u8])->std::borrow::Cow<'_,str>{
    match std::str::from_utf8(bytes){Ok(source)=>std::borrow::Cow::Borrowed(source),Err(_)=>std::borrow::Cow::Owned(bytes.iter().map(|b|char::from(*b)).collect())}
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Node {
    pub kind: String,
    pub x: f32,
    pub y: f32,
    pub text: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Wire {
    pub from: usize,
    pub outlet: usize,
    pub to: usize,
    pub inlet: usize,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Patch {
    #[serde(default)]
    pub preamble: Vec<String>,
    pub header: String,
    pub nodes: Vec<Node>,
    pub wires: Vec<Wire>,
    pub children: BTreeMap<usize, Patch>,
    pub data: BTreeMap<usize, Vec<f32>>,
    pub trailing: BTreeMap<usize, Vec<String>>,
    pub extra: Vec<String>,
    #[serde(default)]
    pub ids: Vec<u32>,
    #[serde(default)]
    pub scalar_layouts: BTreeMap<String, [Option<usize>; 2]>,
}
// Runtime identities are not part of a Pd document's saved contents.
impl PartialEq for Patch {
    fn eq(&self, other: &Self) -> bool {
        self.preamble == other.preamble && self.header == other.header
            && self.nodes == other.nodes
            && self.wires == other.wires
            && self.children == other.children
            && self.data == other.data
            && self.trailing == other.trailing
            && self.extra == other.extra
    }
}
#[derive(Clone, Debug)]
pub struct Widget {
    pub name: String,
    pub width: f32,
    pub height: f32,
    pub low: f32,
    pub high: f32,
    pub logarithmic: bool,
    pub count: usize,
    pub label: String,
    pub label_x: f32,
    pub label_y: f32,
    pub font_size: f32,
    pub font_style: u8,
    pub draw_scale: bool,
    pub background: u32,
    pub foreground: u32,
    pub label_color: u32,
    pub initial: f32,
}
/// Split Pd atoms without losing escaped whitespace in symbols.
pub fn atoms(text: &str) -> Vec<String> {
    let mut result = Vec::new();
    let mut atom = String::new();
    let mut escaped = false;
    for c in text.chars() {
        if c.is_ascii_whitespace() && !escaped {
            if !atom.is_empty() {
                result.push(std::mem::take(&mut atom));
            }
        } else {
            atom.push(c);
        }
        escaped = c == '\\' && !escaped;
    }
    if !atom.is_empty() {
        result.push(atom);
    }
    result
}
fn number(a: &[&str], i: usize, default: f32) -> f32 {
    a.get(i)
        .and_then(|s| s.parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .unwrap_or(default)
}
fn color(a: &[&str], i: usize, default: u32) -> u32 {
    let Some(s) = a.get(i) else { return default };
    if let Some(hex) = s.strip_prefix('#') {
        return u32::from_str_radix(hex, 16).unwrap_or(default);
    }
    // Pd's legacy packed negative colors use six bits per RGB channel.
    if let Ok(v) = s.parse::<i32>() {
        if v < 0 {
            let c = (-1i64 - v as i64) as u32;
            return ((c >> 12 & 63) << 18) | ((c >> 6 & 63) << 10) | ((c & 63) << 2);
        }
        const PALETTE: [u32; 30] = [
            16579836, 10526880, 4210752, 16572640, 16572608, 16579784, 14220504, 14220540,
            14476540, 16308476, 14737632, 8158332, 2105376, 16525352, 16559172, 15263784, 1370132,
            2684148, 3952892, 16003312, 12369084, 6316128, 0, 9177096, 5779456, 7874580, 2641940,
            17488, 5256, 5767248,
        ];
        return PALETTE[v as usize % PALETTE.len()];
    }
    default
}
impl Node {
    pub fn widget(&self) -> Option<Widget> {
        if self.kind != "obj" {
            return None;
        }
        let raw = atoms(&self.text);
        let a: Vec<_> = raw.iter().map(String::as_str).collect();
        let name = a.first()?.strip_prefix("else/").unwrap_or(a[0]);
        let mut w = Widget {
            name: name.into(),
            width: 20.,
            height: 20.,
            low: 0.,
            high: 127.,
            logarithmic: false,
            count: 8,
            label: String::new(),
            label_x: 0.,
            label_y: -8.,
            font_size: 10.,
            font_style: 0,
            draw_scale: false,
            background: 0xfcfcfc,
            foreground: 0x000000,
            label_color: 0x000000,
            initial: 0.,
        };
        let (label, lx, ly, bg, fg, lc) = match name {
            "knob"=>{w.width=number(&a,1,50.).clamp(16.,500.);w.height=w.width;w.low=number(&a,2,0.);w.high=number(&a,3,1.);w.logarithmic=number(&a,4,0.)==1.;w.initial=number(&a,5,0.);w.background=color(&a,8,0xdfdfdf);w.foreground=color(&a,10,0);return Some(w);}
            "button"=>{w.width=number(&a,1,20.).clamp(4.,500.);w.height=number(&a,2,20.).clamp(4.,500.);w.background=color(&a,3,0xdfdfdf);w.foreground=color(&a,4,0x808080);w.count=number(&a,5,0.).clamp(0.,2.)as usize;w.high=1.;return Some(w);}
            "popmenu"=>{w.width=number(&a,1,100.).clamp(20.,1000.);w.height=number(&a,2,20.).clamp(10.,100.);w.font_size=number(&a,3,12.);w.background=color(&a,4,0xdfdfdf);w.foreground=color(&a,5,0);w.initial=number(&a,13,-1.);w.label=a.get(6).filter(|s|**s!="empty").unwrap_or(&"").to_string();w.label_y=w.height/2.;return Some(w);}
            "scope~"=>{w.width=number(&a,1,200.).clamp(20.,2000.);w.height=number(&a,2,140.).clamp(20.,1000.);w.low=number(&a,6,-1.);w.high=number(&a,7,1.);w.background=color(&a,12,0x1e1e1e);w.foreground=color(&a,13,0xbebebe);return Some(w);}
            "note"=>{w.name="cnv".into();w.font_size=number(&a,2,12.).clamp(6.,100.);w.width=number(&a,1,100.).max(10.);w.height=w.font_size+4.;w.background=0xffffff;w.label=a.iter().skip(16).copied().collect::<Vec<_>>().join(" ").trim_matches('"').to_string();w.label_x=0.;w.label_y=w.font_size/2.;if w.width<=10.{w.width=(w.label.chars().count()as f32*w.font_size*0.6).max(10.);}return Some(w);}
            "numbox~"=>{
                w.width=(number(&a,1,6.).clamp(1.,32.)+1.)*number(&a,2,12.).clamp(8.,100.)*0.6+8.;w.height=number(&a,2,12.).clamp(8.,100.)+6.;
                w.font_size=number(&a,2,12.);w.background=color(&a,4,0xc0c0c4);w.foreground=color(&a,5,0x440008);w.initial=number(&a,9,0.);w.low=number(&a,7,-1e37);w.high=number(&a,8,1e37);if w.low==w.high{w.low=-1e37;w.high=1e37;}
                return Some(w);
            }
            "circle"=>{
                w.width=number(&a,1,127.).max(12.);w.height=w.width;w.low=number(&a,2,-1.);w.high=number(&a,3,1.);
                w.background=((number(&a,10,255.).clamp(0.,255.)as u32)<<16)|((number(&a,11,255.).clamp(0.,255.)as u32)<<8)|(number(&a,12,255.).clamp(0.,255.)as u32);
                w.foreground=((number(&a,13,0.).clamp(0.,255.)as u32)<<16)|((number(&a,14,0.).clamp(0.,255.)as u32)<<8)|(number(&a,15,0.).clamp(0.,255.)as u32);return Some(w);
            }
            "slider2d"=>{
                w.width=number(&a,1,127.).max(12.);w.height=number(&a,2,127.).max(12.);
                let rgb=|i|((number(&a,i,255.).clamp(0.,255.)as u32)<<16)|((number(&a,i+1,255.).clamp(0.,255.)as u32)<<8)|(number(&a,i+2,255.).clamp(0.,255.)as u32);
                w.background=rgb(8);w.foreground=if a.len()>13{rgb(11)}else{0};return Some(w);
            }
            "pad"=>{w.width=number(&a,1,127.).max(12.);w.height=number(&a,2,127.).max(12.);let r=number(&a,3,255.).clamp(0.,255.)as u32;let g=number(&a,4,255.).clamp(0.,255.)as u32;let b=number(&a,5,255.).clamp(0.,255.)as u32;w.background=(r<<16)|(g<<8)|b;return Some(w);}
            "keyboard"=>{
                let octaves=number(&a,3,2.).clamp(1.,10.);
                w.name="keyboard".into();w.width=number(&a,1,17.).max(7.)*7.*octaves;w.height=number(&a,2,80.).max(10.);
                w.initial=-1.;w.low=number(&a,4,3.).clamp(-1.,9.)*12.+12.;w.count=(octaves*12.)as usize;w.high=w.low+w.count as f32-1.;
                return Some(w);
            }
            "bng" => {
                w.width = number(&a, 1, 20.);
                w.height = w.width;
                (7, 8, 9, 12, 13, 14)
            }
            "tgl" => {
                w.width = number(&a, 1, 20.);
                w.height = w.width;
                w.high = number(&a, 14, 1.);
                w.initial = number(&a, 13, 0.);
                (5, 6, 7, 10, 11, 12)
            }
            "hsl" | "vsl" => {
                w.width = number(&a, 1, 128.);
                w.height = number(&a, 2, 15.);
                w.low = number(&a, 3, 0.);
                w.high = number(&a, 4, 127.);
                w.logarithmic = number(&a, 5, 0.) != 0.;
                let travel = if name == "hsl" { w.width } else { w.height };
                w.initial = w.slider_value(number(&a, 17, 0.) / (100. * (travel - 1.).max(1.)));
                (9, 10, 11, 14, 15, 16)
            }
            "hradio" | "vradio" => {
                let cell = number(&a, 1, 20.).max(4.);
                w.count = number(&a, 4, 8.).clamp(1., 128.) as usize;
                w.width = if name == "hradio" {
                    cell * w.count as f32
                } else {
                    cell
                };
                w.height = if name == "vradio" {
                    cell * w.count as f32
                } else {
                    cell
                };
                w.high = w.count as f32 - 1.;
                w.initial = number(&a, 15, 0.);
                (7, 8, 9, 12, 13, 14)
            }
            "nbx" => {
                w.width = number(&a, 1, 5.) * 8. + 18.;
                w.height = number(&a, 2, 20.);
                w.low = number(&a, 3, -1e37);
                w.high = number(&a, 4, 1e37);
                w.initial = number(&a, 17, 0.);
                (9, 10, 11, 14, 15, 16)
            }
            "cnv" => {
                w.width = number(&a, 2, 100.);
                w.height = number(&a, 3, 60.);
                (6, 7, 8, 11, 12, 12)
            }
            "vu" => {
                w.width = number(&a, 1, 15.);
                w.height = number(&a, 2, 120.);
                w.low = -100.;
                w.high = 12.;
                w.initial = -101.;
                w.draw_scale = number(&a, 11, 1.) != 0.;
                (4, 5, 6, 9, 10, 10)
            }
            _ => return None,
        };
        w.width = w.width.clamp(4., 4096.);
        w.height = w.height.clamp(4., 4096.);
        w.label = a
            .get(label)
            .filter(|s| **s != "empty" && **s != "-")
            .unwrap_or(&"")
            .replace("\\ ", " ");
        w.label_x = number(&a, lx, 0.);
        w.label_y = number(&a, ly, -8.);
        w.font_style = number(&a, ly + 1, 0.).clamp(0., 2.) as u8;
        w.font_size = number(&a, ly + 2, 10.).clamp(4., 100.);
        w.background = color(&a, bg, 0xfcfcfc);
        w.foreground = color(&a, fg, 0x000000);
        w.label_color = color(&a, lc, 0x000000);
        Some(w)
    }
    pub fn width(&self) -> f32 {
        if let Some(w) = self.widget() {
            return w.width;
        }
        if self.kind == "array" {
            return 260.;
        }
        if self.kind == "floatatom" || self.kind == "symbolatom" {
            return self
                .text
                .split_whitespace()
                .next()
                .and_then(|v| v.parse::<f32>().ok())
                .unwrap_or(5.)
                * 7.
                + 3.;
        }
        (self.text.chars().count() as f32 * 8. + 12.).max(44.)
    }
    pub fn height(&self) -> f32 {
        self.widget()
            .map(|w| w.height)
            .unwrap_or(if self.kind == "array" { 140. } else if self.kind == "floatatom" || self.kind == "symbolatom" { 17. } else { 22. })
    }
    pub fn ports(&self) -> (usize, usize) {
        if self.kind == "text" || self.kind == "array" || self.kind == "declare" {
            return (0, 0);
        }
        let raw = self.text.split_whitespace().next().unwrap_or("");
        let a=raw.strip_prefix("else/").unwrap_or(raw);
        match a {
            "pack" => (match self.text.split_whitespace().count().saturating_sub(1) { 0 => 2, n => n }, 1),
            "unpack" => (1, match self.text.split_whitespace().count().saturating_sub(1) { 0 => 2, n => n }),
            "notein" => (0, 3),
            "t" | "trigger" => {
                let count = self.text.split_whitespace().count() - 1;
                (1, if count == 0 { 2 } else { count })
            }
            "keyboard" => (2, 1),
            "pad" | "slider2d" | "circle" => (1, 1),
            "cnv" => (0, 0),
            "vu" => (2, 2),
            "dac~" => (2, 0),
            "adc~" => (0, 2),
            "js" => (1,0),
            "inlet" | "inlet~" | "r" | "receive" | "r~" | "receive~" | "loadbang" => (0, 1),
            "outlet" | "outlet~" | "s" | "send" | "s~" | "send~" | "print" => (1, 0),
            "+" | "-" | "*" | "/" | "+~" | "-~" | "*~" | "/~" | "osc~" | "phasor~" => (2, 1),
            // Both expose a cutoff inlet. In upstream Pd 0.57 lop~ accepts
            // an audio-rate cutoff; hip~ keeps its float cutoff inlet.
            "lop~" | "hip~" => (2, 1),
            _ => (1, 1),
        }
    }
    pub fn actionable(&self) -> bool {
        (self.kind=="obj"&&(self.text=="loadbang"||self.text.starts_with("js ")||self.text.starts_with("text define ")))
            || self.kind == "msg"
            || self.kind == "floatatom"
            || self.kind == "symbolatom"
            || self
                .widget()
                .is_some_and(|w| w.name != "cnv" && w.name != "vu" && w.name != "scope~")
    }
}
impl Widget {
    pub fn slider_value(&self, fraction: f32) -> f32 {
        let t = fraction.clamp(0., 1.);
        if self.logarithmic && self.low * self.high > 0. {
            self.low * (self.high / self.low).powf(t)
        } else {
            self.low + (self.high - self.low) * t
        }
    }
    pub fn fraction(&self, value: f32) -> f32 {
        if self.low == self.high {
            return 0.;
        }
        if self.logarithmic && self.low * self.high > 0. && value / self.low > 0. {
            (value / self.low).ln() / (self.high / self.low).ln()
        } else {
            (value - self.low) / (self.high - self.low)
        }
    }
}
impl Patch {
    pub fn ensure_ids(&mut self, next: &mut u32) {
        self.ids.resize(self.nodes.len(), 0);
        for id in &mut self.ids {
            if *id == 0 {
                *id = *next;
                *next = next.checked_add(1).expect("Runtime ID limit");
            }
        }
        for child in self.children.values_mut() {
            child.ensure_ids(next);
        }
    }
    pub fn clear_ids(&mut self) {
        self.ids.clear();
        for child in self.children.values_mut() {
            child.clear_ids();
        }
    }
    pub fn find_id(&self, id: u32) -> Option<(Vec<usize>, usize)> {
        if let Some(index) = self.ids.iter().position(|v| *v == id) {
            return Some((vec![], index));
        }
        for (index, child) in &self.children {
            if let Some((mut path, item)) = child.find_id(id) {
                path.insert(0, *index);
                return Some((path, item));
            }
        }
        None
    }
    pub fn set_object_text(&mut self, index: usize, text: &str) -> Result<(), String> {
        let node = self.nodes.get_mut(index).ok_or("Missing object")?;
        if text.contains([';', '\n', '\r']) {
            return Err("Object text contains a record delimiter".into());
        }
        if matches!(node.kind.as_str(), "obj" | "restore")
            && (text == "pd" || text.starts_with("pd "))
        {
            let name = text.strip_prefix("pd").unwrap().trim();
            let name = if name.is_empty() { "subpatch" } else { name };
            if name.split_whitespace().count() != 1 {
                return Err("Use a single subpatch name".into());
            }
            let was_subpatch = node.kind == "restore";
            node.kind = "restore".into();
            node.text = format!("pd {name}");
            let child = self
                .children
                .entry(index)
                .or_insert_with(|| Self::empty(name));
            let mut header = child
                .header
                .split_whitespace()
                .map(str::to_owned)
                .collect::<Vec<_>>();
            if header.len() >= 8 {
                header[6] = name.into();
                child.header = header.join(" ");
            }
            if !was_subpatch {
                self.wires.retain(|w| w.from != index && w.to != index);
            }
        } else {
            node.text = if node.kind=="text" {escape_comment_commas(text)}else{text.into()};
        }
        Ok(())
    }
    pub fn empty(name: &str) -> Self {
        Self {
            preamble:vec![],
            header: format!("#N canvas 0 0 900 650 {name} 0"),
            nodes: vec![],
            wires: vec![],
            children: BTreeMap::new(),
            data: BTreeMap::new(),
            trailing: BTreeMap::new(),
            extra: vec![],
            ids: vec![],
            scalar_layouts: BTreeMap::new(),
        }
    }
    pub fn parse(source: &str) -> Result<Self, String> {
        let records = records(source)?;
        let mut pos = 0;
        while records.get(pos).is_some_and(|r|r.starts_with("#N struct ")){pos+=1;}
        let preamble=records[..pos].to_vec();
        let mut patch = Self::read(&records, &mut pos, 0)?;patch.preamble=preamble;
        if pos != records.len() {
            return Err("Unexpected records after root canvas".into());
        }
        Ok(patch)
    }
    fn read(records: &[String], pos: &mut usize, depth: usize) -> Result<Self, String> {
        if depth > 128 {
            return Err("Subpatch nesting exceeds 128".into());
        }
        let header = records
            .get(*pos)
            .filter(|s| s.starts_with("#N canvas "))
            .ok_or("Missing Pd canvas header")?
            .clone();
        *pos += 1;
        let mut p = Self::empty("");
        p.header = header;
        while let Some(record) = records.get(*pos) {
            let columns=record.rsplit_once(", f ").filter(|(body,width)|body.chars().rev().take_while(|c|*c=='\\').count()%2==0&&width.parse::<usize>().is_ok()&&["#X obj ","#X msg ","#X text ","#X floatatom ","#X symbolatom ","#X listbox "].iter().any(|prefix|record.starts_with(prefix)));
            let tokens=atoms(columns.map(|(body,_)|body).unwrap_or(record));
            let a:Vec<_>=tokens.iter().map(String::as_str).collect();
            if record.starts_with("#X restore ") {
                if depth == 0 {
                    return Err("Unmatched restore".into());
                }
                break;
            }
            if record.starts_with("#N canvas ") {
                let child = Self::read(records, pos, depth + 1)?;
                let restore = records.get(*pos).ok_or("Unclosed subpatch")?;
                let a: Vec<_> = restore.split_whitespace().collect();
                if a.len() < 5 || a[1] != "restore" {
                    return Err("Missing subpatch restore".into());
                }
                p.children.insert(p.nodes.len(), child);
                p.nodes.push(Node {
                    kind: "restore".into(),
                    x: coordinate(a[2])?,
                    y: coordinate(a[3])?,
                    text: a[4..].join(" "),
                });
                *pos += 1;
                continue;
            }
            match a.as_slice() {
                ["#X","scalar",template,values @ ..]=>{
                    let declaration=records.iter().find_map(|r|{let a=atoms(r);(a.first().is_some_and(|v|v=="#N")&&a.get(1).is_some_and(|v|v=="struct")&&a.get(2).is_some_and(|v|v==template)).then_some(a)});
                    let layout=if let Some(a)=declaration{let fields=a[3..].chunks_exact(2).map(|f|f[1].as_str()).collect::<Vec<_>>();[fields.iter().position(|v|*v=="x"),fields.iter().position(|v|*v=="y")]}
                        else{[0,1].map(|i|values.get(i).and_then(|s|s.parse::<f32>().ok()).filter(|v|v.is_finite()).map(|_|i))};
                    let xy=layout.map(|i|i.map(|i|values.get(i).ok_or("Missing scalar field".to_owned()).and_then(|v|coordinate(v))).transpose().map(|v|v.unwrap_or(0.)));
                    p.scalar_layouts.insert((*template).into(),layout);
                    p.nodes.push(Node{kind:"scalar".into(),x:xy[0].clone()?,y:xy[1].clone()?,text:format!("{template} {}",values.join(" "))});
                },
                [
                    "#X",
                    kind @ ("obj" | "msg" | "text" | "floatatom" | "symbolatom" | "listbox"),
                    x,
                    y,
                    rest @ ..,
                ] => {
                    let mut text=rest.join(" ");
                    if let Some((_,width))=columns{p.trailing.entry(p.nodes.len()).or_default().push(format!("#X f {width}"));}
                    if let Some((body,width))=text.rsplit_once(", f ").filter(|(body,width)|body.chars().rev().take_while(|c|*c=='\\').count()%2==0&&width.parse::<usize>().is_ok()){
                        p.trailing.entry(p.nodes.len()).or_default().push(format!("#X f {width}"));text=body.to_owned();
                    }
                    p.nodes.push(Node {kind:kind.to_string(),x:coordinate(x)?,y:coordinate(y)?,text});
                },
                ["#X", "array", name, size, rest @ ..] => {
                    let len: usize = size.parse().map_err(|_| "Invalid array size")?;
                    if len > 1_000_000 {
                        return Err("Array exceeds one million samples".into());
                    }
                    p.data.insert(p.nodes.len(), vec![0.; len]);
                    p.nodes.push(Node {
                        kind: "array".into(),
                        x: 25.,
                        y: 35.,
                        text: format!("{name} {size} {}", rest.join(" ")),
                    });
                }
                ["#A", offset, values @ ..] => {
                    let index = p
                        .nodes
                        .len()
                        .checked_sub(1)
                        .ok_or("Array data without object")?;
                    let Ok(offset) = offset.parse::<usize>() else {
                        p.trailing.entry(index).or_default().push(record.clone());
                        *pos += 1;
                        continue;
                    };
                    let data = p.data.entry(index).or_default();
                    let end = offset
                        .checked_add(values.len())
                        .filter(|n| *n <= 1_000_000)
                        .ok_or("Array data too large")?;
                    data.resize(data.len().max(end), 0.);
                    for (i, v) in values.iter().enumerate() {
                        data[offset + i] = coordinate(v)?;
                    }
                }
                ["#X", "connect", from, outlet, to, inlet] => p.wires.push(Wire {
                    from: from.parse().map_err(|_| "Invalid source")?,
                    outlet: outlet.parse().map_err(|_| "Invalid outlet")?,
                    to: to.parse().map_err(|_| "Invalid destination")?,
                    inlet: inlet.parse().map_err(|_| "Invalid inlet")?,
                }),
                ["#X", "declare", ..] => p.extra.push(record.clone()),
                ["#N", "struct", ..] => p.extra.push(record.clone()),
                // Cyclone objects save owned data using #C (analogous to #A).
                // Keep it attached to its owner so editing/copying retains it.
                ["#C", ..] => {
                    let index=p.nodes.len().checked_sub(1).ok_or("Embedded object data without object")?;
                    p.trailing.entry(index).or_default().push(record.clone());
                }
                ["#X", "coords" | "xlabel" | "ylabel" | "xticks" | "yticks", ..] => p.extra.push(record.clone()),
                ["#X", "f", ..] => {
                    let index = p
                        .nodes
                        .len()
                        .checked_sub(1)
                        .ok_or("Text width without object")?;
                    p.trailing.entry(index).or_default().push(record.clone());
                }
                _ => {
                    return Err(format!(
                        "Unsupported record (document was not replaced): {record}"
                    ));
                }
            }
            *pos += 1;
        }
        for w in &p.wires {
            if w.from >= p.nodes.len() || w.to >= p.nodes.len() {
                return Err("Connection references missing object".into());
            }
        }
        Ok(p)
    }
    pub fn source(&self) -> String {
        self.serialize(None, &[])
    }
    pub fn runtime_source(&self) -> String {
        self.serialize(Some(()), &[])
    }
    fn serialize(&self, runtime: Option<()>, path: &[usize]) -> String {
        let mut s=self.preamble.iter().map(|r|format!("{r};\n")).collect::<String>();
        s.push_str(&format!("{};\n", self.header));
        for record in self
            .extra
            .iter()
            .filter(|record| record.starts_with("#X declare ")||record.starts_with("#N struct "))
        {
            s.push_str(record);
            s.push_str(";\n");
        }
        for (i, n) in self.nodes.iter().enumerate() {
            if let Some(child) = self.children.get(&i) {
                let mut next = path.to_vec();
                next.push(i);
                s.push_str(&child.serialize(runtime, &next));
            }
            match n.kind.as_str() {
                "scalar"=>{let mut a=atoms(&n.text);let layout=self.scalar_layouts.get(&a[0]).copied().unwrap_or_else(||[1,2].map(|i|a.get(i).and_then(|v|v.parse::<f32>().ok()).map(|_|i-1)));for(axis,index)in layout.into_iter().enumerate(){if let Some(i)=index{if let Some(value)=a.get_mut(i+1){*value=if axis==0{n.x}else{n.y}.to_string();}}}s.push_str(&format!("#X scalar {};\n",a.join(" ")));},
                "array" | "declare" => s.push_str(&format!("#X {} {};\n", n.kind, n.text)),
                _ => s.push_str(&format!("#X {} {} {} {};\n", n.kind, n.x, n.y, n.text)),
            }
            if let Some(data) = self.data.get(&i) {
                for (chunk, values) in data.chunks(128).enumerate() {
                    s.push_str(&format!(
                        "#A {} {};\n",
                        chunk * 128,
                        values
                            .iter()
                            .map(ToString::to_string)
                            .collect::<Vec<_>>()
                            .join(" ")
                    ));
                }
            }
            if let Some(records) = self.trailing.get(&i) {
                for record in records {
                    s.push_str(record);
                    s.push_str(";\n");
                }
            }
        }
        let mut wires = self.wires.clone();
        if runtime.is_some() {
            let mut next = self.nodes.len();
            for (i, n) in self.nodes.iter().enumerate() {
                if n.actionable() {
                    let key = Self::key(path, i);
                    s.push_str(&format!(
                        "#X obj 0 0 r __gpui_in_{key};\n#X obj 0 0 s __gpui_out_{key};\n"
                    ));
                    wires.push(Wire {
                        from: next,
                        outlet: 0,
                        to: i,
                        inlet: 0,
                    });
                    wires.push(Wire {
                        from: i,
                        outlet: 0,
                        to: next + 1,
                        inlet: 0,
                    });
                    next += 2;
                } else if n.kind == "array" {
                    let key = Self::key(path, i);
                    let name = n.text.split_whitespace().next().unwrap_or("");
                    s.push_str(&format!(
                        "#X obj 0 0 r __gpui_array_{key};\n#X obj 0 0 s {name};\n"
                    ));
                    wires.push(Wire {
                        from: next,
                        outlet: 0,
                        to: next + 1,
                        inlet: 0,
                    });
                    next += 2;
                } else if n.widget().is_some_and(|w| w.name == "vu") {
                    let key = Self::key(path, i);
                    s.push_str(&format!("#X obj 0 0 s __gpui_out_{key};\n"));
                    for wire in self.wires.iter().filter(|w| w.to == i && w.inlet == 0) {
                        wires.push(Wire {
                            from: wire.from,
                            outlet: wire.outlet,
                            to: next,
                            inlet: 0,
                        });
                    }
                    next += 1;
                }
            }
        }
        for w in wires {
            s.push_str(&format!(
                "#X connect {} {} {} {};\n",
                w.from, w.outlet, w.to, w.inlet
            ));
        }
        for extra in self
            .extra
            .iter()
            .filter(|record| !record.starts_with("#X declare ")&&!record.starts_with("#N struct "))
        {
            s.push_str(extra);
            s.push_str(";\n");
        }
        s
    }
    pub fn key(path: &[usize], index: usize) -> String {
        path.iter()
            .chain(std::iter::once(&index))
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("_")
    }
    pub fn at(&self, path: &[usize]) -> &Self {
        path.iter().fold(self, |p, i| &p.children[i])
    }
    pub fn at_mut(&mut self, path: &[usize]) -> &mut Self {
        let mut p = self;
        for i in path {
            p = p.children.get_mut(i).expect("Validated canvas path");
        }
        p
    }
    pub fn valid_path(&self, path: &[usize]) -> bool {
        let mut p = self;
        for i in path {
            let Some(child) = p.children.get(i) else {
                return false;
            };
            p = child;
        }
        true
    }
    pub fn ports(&self, index: usize) -> (usize, usize) {
        if let Some(child) = self.children.get(&index) {
            return (
                child
                    .nodes
                    .iter()
                    .filter(|n| matches!(n.text.as_str(), "inlet" | "inlet~"))
                    .count(),
                child
                    .nodes
                    .iter()
                    .filter(|n| matches!(n.text.as_str(), "outlet" | "outlet~"))
                    .count(),
            );
        }
        self.nodes[index].ports()
    }
    pub fn graph_size(&self) -> Option<(f32, f32)> {
        let c = self.extra.iter().find(|s| s.starts_with("#X coords "))?;
        let a: Vec<_> = c.split_whitespace().collect();
        if number(&a, 8, 0.) != 0. {
            Some((
                number(&a, 6, 260.).clamp(20., 4096.),
                number(&a, 7, 140.).clamp(20., 4096.),
            ))
        } else {
            None
        }
    }
    /// Pd file escaping is decoded before binbuf_restore and atom_string.
    /// A standalone semicolon becomes ";\n"; backslash-n is never a newline.
    pub fn display_text(&self,index:usize)->String{
        fn unquote(text:&str)->String{let mut result=String::new();let mut chars=text.chars();while let Some(c)=chars.next(){if c=='\\'{if let Some(c)=chars.next(){result.push(c);}}else{result.push(c);}}result}
        let mut result=String::new();
        for raw in atoms(&self.nodes[index].text){let atom=unquote(&raw);if atom==";"||atom==","{if result.ends_with(' '){result.pop();}result.push_str(&atom);result.push(if atom==";"{'\n'}else{' '});}else{
            let symbol=unquote(&atom);let chars:Vec<_>=symbol.chars().collect();for (i,c) in chars.iter().copied().enumerate(){if matches!(c,','|';'|'\\'|' '){result.push('\\');}if c=='$'&&chars.get(i+1).is_some_and(char::is_ascii_digit)&&atom.contains("\\$"){result.push('\\');}result.push(c);}result.push(' ');
        }}if result.ends_with(' '){result.pop();}result
    }
    pub fn text_columns(&self,index:usize)->Option<usize>{self.trailing.get(&index).and_then(|records|records.iter().rev().find_map(|r|r.strip_prefix("#X f ")?.parse::<usize>().ok())).filter(|n|*n>0).map(|n|n.clamp(1,4096))}
    /// Match rtext_formattext's word wrapping and explicit semicolon breaks.
    pub fn comment_lines(&self,index:usize)->Vec<String>{
        let columns=self.text_columns(index).unwrap_or(60);let text=self.display_text(index);let mut rest:Vec<char>=text.chars().collect();let mut lines=vec![];
        while !rest.is_empty(){let limit=columns.min(rest.len());let newline=rest[..limit].iter().position(|c|*c=='\n');let (cut,eat)=if let Some(cut)=newline{(cut,1)}else if rest.len()>columns{rest[..=columns].iter().rposition(|c|*c==' ').map(|cut|(cut,1)).unwrap_or((columns,0))}else{(rest.len(),0)};lines.push(rest[..cut].iter().collect());rest.drain(..cut+eat);}
        if lines.is_empty(){lines.push(String::new());}lines
    }
    pub fn dimensions(&self, index: usize) -> (f32, f32) {
        if self.nodes[index].kind=="text"||matches!(self.nodes[index].kind.as_str(),"obj"|"msg")&&self.nodes[index].widget().is_none(){let lines=self.comment_lines(index);let columns=self.text_columns(index).unwrap_or_else(||lines.iter().map(|l|l.chars().count()).max().unwrap_or(0));return ((columns as f32*8.+8.).max(8.),(lines.len()as f32*15.+if self.nodes[index].kind=="text"{0.}else{4.}).max(if self.nodes[index].kind=="text"{15.}else{22.}));}
        self.children
            .get(&index)
            .and_then(Self::graph_size)
            .unwrap_or((self.nodes[index].width(), self.nodes[index].height()))
    }
    pub fn hit_test(&self, x: f32, y: f32, running: bool) -> Option<usize> {
        let contains = |i: usize, padding: f32| {
            let n = &self.nodes[i];
            let (w, h) = self.dimensions(i);
            x >= n.x - padding
                && x <= n.x + w + padding
                && y >= n.y - padding
                && y <= n.y + h + padding
        };
        // Comments and decorative canvases can have bounds larger than their
        // visible contents. They must never steal a widget's actual click area.
        let functional = (0..self.nodes.len())
            .rev()
            .find(|&i| self.nodes[i].actionable() && contains(i, 0.));
        if functional.is_some() {
            return functional;
        }
        if running {
            return (0..self.nodes.len()).rev().find(|&i| {
                (self.children.contains_key(&i) || self.nodes[i].kind == "array") && contains(i, 0.)
            });
        }
        for padding in [0., 5.] {
            if let Some(i) = (0..self.nodes.len()).rev().find(|&i| {
                !matches!(self.nodes[i].kind.as_str(), "text" | "declare") && contains(i, padding)
            }) {
                return Some(i);
            }
        }
        (0..self.nodes.len())
            .rev()
            .find(|&i| self.nodes[i].kind == "text" && contains(i, 0.))
    }
    pub fn delete(&mut self, index: usize) {
        self.nodes.remove(index);
        if index < self.ids.len() {
            self.ids.remove(index);
        }
        self.wires.retain(|w| w.from != index && w.to != index);
        for w in &mut self.wires {
            if w.from > index {
                w.from -= 1;
            }
            if w.to > index {
                w.to -= 1;
            }
        }
        self.children = std::mem::take(&mut self.children)
            .into_iter()
            .filter(|(i, _)| *i != index)
            .map(|(i, p)| (if i > index { i - 1 } else { i }, p))
            .collect();
        self.data = std::mem::take(&mut self.data)
            .into_iter()
            .filter(|(i, _)| *i != index)
            .map(|(i, p)| (if i > index { i - 1 } else { i }, p))
            .collect();
        self.trailing = std::mem::take(&mut self.trailing)
            .into_iter()
            .filter(|(i, _)| *i != index)
            .map(|(i, p)| (if i > index { i - 1 } else { i }, p))
            .collect();
    }
}
// Commas in programmatically edited comments are literal punctuation, not
// Pd message separators. Keep already escaped source text unchanged.
fn escape_comment_commas(text:&str)->String {
    let mut result=String::with_capacity(text.len());let mut escaped=false;
    for c in text.chars(){if c==','&&!escaped{result.push('\\');}result.push(c);escaped=c=='\\'&&!escaped;}
    result
}
fn coordinate(s: &str) -> Result<f32, String> {
    s.parse::<f32>()
        .ok()
        .filter(|x| x.is_finite())
        .ok_or_else(|| format!("Invalid finite number: {s}"))
}
fn records(source: &str) -> Result<Vec<String>, String> {
    fn record_text(text:&str)->&str{
        let text=text.trim_start();let mut end=text.len();
        while let Some(last)=text[..end].chars().next_back().filter(|c|c.is_whitespace()){
            let before=end-last.len_utf8();
            if text[..before].chars().rev().take_while(|c|*c=='\\').count()%2==1{break;}
            end=before;
        }
        &text[..end]
    }
    let mut result = vec![];
    let mut current = String::new();
    let mut escaped = false;
    for line in source.split_inclusive('\n') {
        // Some upstream help writers omit the terminator on an object line.
        // Recover only at a following explicit Pd record, never within text
        // or #A/#C payloads. The input file remains untouched; runtime/saved
        // serialization uses canonical semicolon-delimited records.
        let mut next=line.split_whitespace();
        let boundary=matches!((next.next(),next.next()),
            (Some("#X"),Some("obj"|"msg"|"text"|"floatatom"|"symbolatom"|"listbox"|"restore"|"connect"|"coords"|"f"|"scalar"|"array"|"declare"))|
            (Some("#N"),Some("canvas"|"struct"))|
            (Some("#A"|"#C"),Some(_)));
        if boundary&&current.trim_start().starts_with("#X obj ") {
            result.push(record_text(&current).to_owned());current.clear();escaped=false;
        }
        for c in line.chars() {
        if c == ';' && !escaped {
            if !current.trim().is_empty() {
                result.push(record_text(&current).to_owned());
            }
            current.clear();
        } else {
            current.push(c);
        }
        escaped = c == '\\' && !escaped;
        }
    }
    if !current.trim().is_empty() {
        return Err("Unterminated Pd record".into());
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    #[test] fn edited_comments_escape_commas_idempotently(){
        let mut p=Patch::parse("#N canvas 0 0 400 300 12;#X text 20 20 placeholder;").unwrap();
        p.set_object_text(0,"DATA ROCKET, layered polygon artwork").unwrap();
        assert_eq!(p.nodes[0].text,r"DATA ROCKET\, layered polygon artwork");
        let source=p.source();let encoded=p.nodes[0].text.clone();p.set_object_text(0,&encoded).unwrap();assert_eq!(p.source(),source);
        assert_eq!(Patch::parse(&source).unwrap(),p);
    }
    #[test]
    fn escaped_trailing_space_is_preserved_in_messages(){
        let source="#N canvas 0 0 400 300 12;#X msg 20 20 symbol \\ ;#X text 20 80 last;";
        let patch=Patch::parse(source).unwrap();assert_eq!(patch.nodes[0].text,"symbol \\ ");
        assert!(patch.source().contains("symbol \\ ;"));assert_eq!(Patch::parse(&patch.source()).unwrap(),patch);
    }
    #[test]
    fn empty_message_width_suffix_is_not_part_of_the_y_coordinate(){
        let patch=Patch::parse("#N canvas 0 0 400 300 12;#X msg 154 448, f 7;").unwrap();
        assert_eq!(patch.nodes[0].y,448.);assert_eq!(patch.nodes[0].text,"");assert_eq!(patch.text_columns(0),Some(7));
        assert_eq!(Patch::parse(&patch.source()).unwrap(),patch);
    }
    #[test]
    fn upstream_unterminated_object_line_uses_next_explicit_record_boundary(){
        let source="#N canvas 0 0 400 300 12;\n#X obj 20 20 else/display -fontsize 12\n#X text 20 80 explanatory text;\n#X msg 20 120 list a b;\n#X connect 2 0 0 0;";
        let patch=Patch::parse(source).unwrap();assert_eq!(patch.nodes.len(),3);
        assert_eq!(patch.nodes[0].text,"else/display -fontsize 12");
        assert_eq!(patch.nodes[1].text,"explanatory text");
        assert_eq!(Patch::parse(&patch.source()).unwrap(),patch);
    }
    #[test]
    fn record_recovery_does_not_split_multiline_comments_or_escaped_delimiters(){
        let patch=Patch::parse("#N canvas 0 0 400 300 12;\n#X text 20 20 first line\n#X text is literal text here;\n#X msg 20 80 one \\; two;").unwrap();
        assert_eq!(patch.nodes.len(),2);assert!(patch.nodes[0].text.contains("#X text is literal"));
        assert!(patch.nodes[1].text.contains("\\;"));
    }
    #[test]
    fn inline_template_declarations_stay_inside_the_owning_canvas(){
        let patch=Patch::parse("#N canvas 0 0 400 300 12;#N struct \\$0-pixel float color;#X obj 20 20 struct \\$0-pixel float color;").unwrap();
        let saved=patch.source();assert!(saved.starts_with("#N canvas 0 0 400 300 12;\n#N struct \\$0-pixel float color;"));
        assert_eq!(Patch::parse(&saved).unwrap(),patch);
    }
    #[test]
    fn cyclone_owned_data_round_trips_without_changing_wire_indices(){
        let source="#N canvas 0 0 400 300 12;#X obj 20 20 cyclone/coll @embed 1;#C 0 zero;#C 1 one;#C flags 1 0;#C restore;#X obj 20 100 print;#X connect 0 0 1 0;";
        let patch=Patch::parse(source).unwrap();assert_eq!(patch.nodes.len(),2);
        assert_eq!(patch.trailing[&0],vec!["#C 0 zero","#C 1 one","#C flags 1 0","#C restore"]);
        assert_eq!(Patch::parse(&patch.source()).unwrap(),patch);
        let mut patch=patch;patch.ensure_ids(&mut 1);let doc=crate::live::LiveDocument::new(&patch,false,true);
        assert!(doc.nodes[0].fragment.contains("#C 1 one;"));assert!(!doc.nodes[1].fragment.contains("#C"));
    }
    #[test]
    fn orphan_cyclone_owned_data_is_rejected(){
        assert!(Patch::parse("#N canvas 0 0 400 300 12;#C restore;").is_err());
    }
    #[test]
    fn escaped_space_array_names_keep_the_size_atom(){
        let patch=Patch::parse("#N canvas 0 0 400 300 12;#X array invisible\\ name 256 float 1;").unwrap();
        assert_eq!(patch.data[&0].len(),256);assert_eq!(Patch::parse(&patch.source()).unwrap(),patch);
        assert_eq!(atoms("array non\u{a0}breaking 32"),["array","non\u{a0}breaking","32"]);
    }
    #[test]
    fn template_preamble_and_scalars_survive_document_roundtrip(){
        let source="#N struct triangle float x float y;#N canvas 0 0 400 300 12;#X scalar triangle 140 155 \\;;#X obj 0 0 struct triangle float x float y;#X obj 0 20 filledpolygon 350 220 4 0 0 20 -40 40 0;";
        let patch=Patch::parse(source).unwrap();assert_eq!(patch.preamble.len(),1);assert_eq!(patch.nodes[0].kind,"scalar");
        assert!(patch.source().starts_with("#N struct triangle"));assert_eq!(Patch::parse(&patch.source()).unwrap(),patch);
    }
    #[test]
    fn scalars_without_xy_fields_preserve_their_payload(){
        let source="#N struct polygon float color;#N canvas 0 0 400 300 12;#N canvas 0 0 200 200 display 0;#X scalar polygon 506 \\;;#X restore 20 20 pd display;";
        let patch=Patch::parse(source).unwrap();let child=&patch.children[&0];
        assert_eq!((child.nodes[0].x,child.nodes[0].y),(0.,0.));
        assert!(patch.source().contains("#X scalar polygon 506 \\;;"));
        assert_eq!(Patch::parse(&patch.source()).unwrap(),patch);
    }
    #[test]
    fn escaped_invisible_array_symbols_keep_the_size_in_its_own_atom(){
        let patch=Patch::parse("#N canvas 0 0 400 300 12;#X array \\ \u{a0}\\ \u{a0} 441 float 1;").unwrap();
        assert_eq!(patch.data[&0].len(),441);
    }
    #[test]
    fn legacy_comment_decode_keeps_original_bytes_outside_the_model(){
        assert_eq!(decode_source(b"text \xb0").as_ref(),"text °");
        assert_eq!(decode_source("text é".as_bytes()).as_ref(),"text é");
    }
    use super::*;
    #[test]
    fn bang_circle_is_not_shadowed_by_the_risset_play_comment() {
        let p=Patch::parse("#N canvas 0 0 613 599 12;#X obj 118 302 bng 19 250 50 0 empty empty empty 0 -6 0 8 #dfdfdf #000000 #000000;#X text 53 302 play -->;").unwrap();
        // The old reverse-order hit test chose the comment at the circle center.
        for (x, y) in [
            (127.5, 311.5),
            (119., 303.),
            (136., 320.),
            (118., 311.),
            (137., 311.),
        ] {
            assert_eq!(p.hit_test(x, y, true), Some(0));
            assert_eq!(p.hit_test(x, y, false), Some(0));
        }
        assert_eq!(p.hit_test(90., 310., false), Some(1));
        assert_eq!(p.hit_test(90., 310., true), None);
        assert_eq!(p.hit_test(138., 311., true), None);
    }
    #[test]
    fn decorative_canvas_cannot_intercept_controls_in_run_mode() {
        let p=Patch::parse("#N canvas 0 0 400 300 12;#X obj 50 50 tgl 20 0 empty empty empty 0 -8 0 10 #ffffff #000000 #000000 0 1;#X obj 0 0 cnv 15 200 150 empty empty panel 4 12 0 12 #e0e0e0 #000000 0;").unwrap();
        assert_eq!(p.hit_test(60., 60., true), Some(0));
        assert_eq!(p.hit_test(100., 100., true), None);
        assert_eq!(p.hit_test(100., 100., false), Some(1));
    }

    #[test]
    fn typing_pd_creates_and_renames_a_real_subpatch() {
        let mut p = Patch::parse(include_str!("../patches/hello.pd")).unwrap();
        p.set_object_text(2, "pd voice").unwrap();
        assert_eq!(p.nodes[2].kind, "restore");
        assert!(p.children.contains_key(&2));
        p.set_object_text(2, "pd renamed").unwrap();
        assert!(p.children[&2].header.contains("renamed"));
        assert_eq!(p, Patch::parse(&p.source()).unwrap());
    }
    #[test]
    fn upstream_gui_help_patches_roundtrip() {
        for source in [
            include_str!("../tests/fixtures/sliders-help.pd"),
            include_str!("../tests/fixtures/toggle-help.pd"),
            include_str!("../tests/fixtures/radio-help.pd"),
        ] {
            let p = Patch::parse(source).unwrap();
            assert_eq!(p, Patch::parse(&p.source()).unwrap());
        }
    }
    #[test]
    fn comment_layout_respects_upstream_escaping_and_saved_width(){
        let p=Patch::parse(r"#N canvas 0 0 800 600 12;#X text 20 20 hello world again \, yes, f 12;#X text 20 80 first \; second;#X text 20 140 one two three four;#X f 7;#X text 20 200 first\nsecond;#X text 20 230 literal \\\\n;#X obj 20 260 pack f f 200, f 13;#X text 20 290 literal \, f 12;").unwrap();
        assert_eq!(p.comment_lines(0),["hello world","again, yes"]);assert_eq!(p.comment_lines(1),["first;","second"]);assert_eq!(p.comment_lines(2),["one two","three","four"]);assert_eq!(p.comment_lines(3),["firstnsecond"]);assert_eq!(p.comment_lines(4),[r"literal \\n"]);assert_eq!(p.nodes[5].text,"pack f f 200");assert_eq!(p.ports(5),(3,1));assert_eq!(p.text_columns(5),Some(13));assert_eq!(p.display_text(6),"literal, f 12");assert_eq!(p.text_columns(6),None);assert_eq!(p.dimensions(0).1,30.);assert_eq!(p,Patch::parse(&p.source()).unwrap());
    }
    #[test]
    fn text_width_stays_with_its_object() {
        let p = Patch::parse(
            "#N canvas 0 0 800 600 12;#X text 20 20 hello;#X f 12;#X obj 20 60 osc~ 220;",
        )
        .unwrap();
        let s = p.source();
        assert!(s.find("#X f 12").unwrap() < s.find("osc~").unwrap());
    }
    #[test]
    fn roundtrip() {
        let p = Patch::parse(include_str!("../patches/hello.pd")).unwrap();
        assert_eq!(p, Patch::parse(&p.source()).unwrap());
    }
    #[test]
    fn nested_arrays_roundtrip() {
        let p = Patch::parse(include_str!("../patches/editor-demo.pd")).unwrap();
        assert_eq!(p, Patch::parse(&p.source()).unwrap());
        assert_eq!(p.children.len(), 2);
        assert!(p.children.values().any(|p| !p.data.is_empty()));
    }
    #[test]
    fn malformed_nesting_rejected() {
        assert!(Patch::parse("#N canvas 0 0 1 1 12; #N canvas 0 0 1 1 12;").is_err());
    }
    #[test]
    fn deleting_reindexes_children() {
        let mut p = Patch::parse(include_str!("../patches/editor-demo.pd")).unwrap();
        let old = p.children.keys().copied().collect::<Vec<_>>();
        p.delete(0);
        assert_eq!(
            p.children.keys().copied().collect::<Vec<_>>(),
            old.iter().map(|i| i - 1).collect::<Vec<_>>()
        );
    }
    #[test]
    fn escaped_semicolon() {
        let p = Patch::parse("#N canvas 0 0 1 1 12; #X msg 1 2 hello \\; world;").unwrap();
        assert_eq!(p.nodes[0].text, "hello \\; world");
    }
    #[test]
    fn runtime_proxies_do_not_change_document() {
        let p = Patch::parse(include_str!("../patches/editor-demo.pd")).unwrap();
        assert!(!p.source().contains("__gpui"));
        let runtime = Patch::parse(&p.runtime_source()).unwrap();
        assert!(runtime.nodes.len() > p.nodes.len());
        for w in &runtime.wires {
            assert!(w.from < runtime.nodes.len() && w.to < runtime.nodes.len());
        }
    }
    #[test]
    fn slider_log_mapping() {
        let n = Node {
            kind: "obj".into(),
            x: 0.,
            y: 0.,
            text: "hsl 128 15 1 100 1 0 empty empty empty 0 -8 0 10 #ffffff #000000 #000000 0 1"
                .into(),
        };
        let w = n.widget().unwrap();
        assert!((w.slider_value(0.5) - 10.).abs() < 0.001);
    }
}
#[test]
fn declaration_metadata_does_not_shift_connection_indices() {
    let p=Patch::parse("#N canvas 0 0 800 600 12;#X declare -path ./;#X obj 20 20 osc~ 440;#X obj 20 80 dac~;#X connect 0 0 1 0;").unwrap();
    assert_eq!(p.nodes.len(), 2);
    assert_eq!(p.nodes[0].text, "osc~ 440");
    assert_eq!(p.wires[0].from, 0);
    assert_eq!(p.wires[0].to, 1);
    assert!(p.source().find("#X declare").unwrap() < p.source().find("#X obj").unwrap());
    assert_eq!(p, Patch::parse(&p.source()).unwrap());
}

#[test]
fn escaped_widget_labels_preserve_fonts_colors_and_saved_values() {
    let n = Node {
        kind: "obj".into(),
        x: 0.,
        y: 0.,
        text: "hsl 128 15 0 127 0 0 empty empty cutoff\\ frequency 4 -10 1 16 10 22 0 6350 1"
            .into(),
    };
    let w = n.widget().unwrap();
    assert_eq!(w.label, "cutoff frequency");
    assert_eq!(w.font_size, 16.);
    assert_eq!(w.font_style, 1);
    assert_eq!(w.background, 14737632);
    assert_eq!(w.foreground, 0);
    assert_eq!(w.initial, 63.5);
    assert_eq!(atoms(&n.text)[17], "6350");
    assert_eq!(atoms(&n.text).join(" "), n.text);
}

#[test]
fn canvas_label_uses_its_own_font_argument_positions() {
    let n = Node { kind: "obj".into(), x: 0., y: 0., text:
        "cnv 15 400 25 empty empty Analog\\ Synth\\ Style\\ Sequencer 15 13 0 16 #dfdfdf #000000 0".into() };
    let w = n.widget().unwrap();
    assert_eq!(w.label, "Analog Synth Style Sequencer");
    assert_eq!((w.width, w.height, w.font_size), (400., 25., 16.));
    assert_eq!(w.background, 0xdfdfdf);
}

#[test]
fn pack_and_unpack_ports_follow_creation_arguments() {
    let patch=Patch::parse("#N canvas 0 0 100 100 12;#X obj 0 0 pack;#X obj 0 20 unpack;#X obj 0 40 pack f;#X obj 0 60 pack f f f f f f f f f f f f f f f f;#X obj 0 80 unpack f f f;#X obj 0 100 notein;").unwrap();
    assert_eq!(patch.ports(0),(2,1));assert_eq!(patch.ports(1),(1,2));
    assert_eq!(patch.ports(2),(1,1));assert_eq!(patch.ports(3),(16,1));
    assert_eq!(patch.ports(4),(1,3));assert_eq!(patch.ports(5),(0,3));
}

#[test]
fn one_pole_filters_expose_the_cutoff_inlet() {
    let patch=Patch::parse("#N canvas 0 0 100 100 12;#X obj 0 0 lop~ 2400;#X obj 0 30 hip~ 60;").unwrap();
    assert_eq!(patch.ports(0),(2,1));assert_eq!(patch.ports(1),(2,1));
}
