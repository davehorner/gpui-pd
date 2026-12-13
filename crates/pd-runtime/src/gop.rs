//! Runtime views of graph-on-parent abstractions; never serialized into .pd source.
use serde::{Serialize,Deserialize};
use crate::model::{Node,Patch};
#[derive(Clone,Debug,Serialize,Deserialize)]
pub struct View {
    pub owner:u32,pub width:f32,pub height:f32,#[serde(default="yes")]pub graph:bool,#[serde(default)]pub abstraction:bool,#[serde(default)] pub hide_text:bool,pub controls:Vec<Control>,
}
#[derive(Clone,Debug,Serialize,Deserialize)]
pub struct Control {
    pub id:u32,pub x:f32,pub y:f32,pub flags:u8,pub source:String,#[serde(default)]pub display:String,
    #[serde(default)]pub width:f32,#[serde(default)]pub height:f32,#[serde(default="default_range")]pub range:[f32;2],
    #[serde(default)]pub choices:Vec<String>,
    #[serde(skip)] pub node:Option<Node>,
}
fn yes()->bool{true}
fn default_range()->[f32;2]{[1.,-1.]}
impl Control{
    pub fn parse_node(&mut self)->Result<(),String>{let patch=Patch::parse(&format!("#N canvas 0 0 100 100 12;\n{}",self.source))?;let mut node=patch.nodes.into_iter().next().ok_or("Missing runtime control")?;node.x=self.x;node.y=self.y;self.node=Some(node);Ok(())}
}
impl View {
    pub fn parse(source:&str)->Result<Vec<Self>,String>{
        let mut views:Vec<Self>=serde_json::from_str(source).map_err(|e|e.to_string())?;
        if views.len()>4096{return Err("Too many GOP views".into());}
        for view in &mut views {
            if !view.width.is_finite()||!view.height.is_finite()||view.width<=0.||view.height<=0. {return Err("Invalid GOP geometry".into());}
            view.controls.retain(|c|c.x.is_finite()&&c.y.is_finite()&&c.x>=0.&&c.y>=0.&&c.x<view.width&&c.y<view.height);
            for control in &mut view.controls {
                control.parse_node()?;
            }
        }
        Ok(views)
    }
}

#[derive(Clone,Serialize,Deserialize)]
pub struct RuntimeView{pub owner:u32,#[serde(default)]pub children:Vec<RuntimeView>,#[serde(default)]pub extra:Vec<String>,pub name:String,pub directory:String,pub nodes:Vec<Control>,pub wires:Vec<crate::live::LiveWire>,pub gops:Vec<View>}
impl RuntimeView{
    pub fn parse(source:&str)->Result<Self,String>{let mut view:Self=serde_json::from_str(source).map_err(|e|e.to_string())?;for node in &mut view.nodes{node.parse_node()?;}for child in &mut view.children{*child=Self::parse(&serde_json::to_string(child).map_err(|e|e.to_string())?)?;}view.gops=View::parse(&serde_json::to_string(&view.gops).map_err(|e|e.to_string())?)?;Ok(view)}
    pub fn patch(&self)->Patch{let mut patch=Patch::parse("#N canvas 0 0 900 650 12;").unwrap();patch.extra=self.extra.clone();for control in &self.nodes{if let Some(node)=&control.node{let index=patch.nodes.len();let parsed=Patch::parse(&format!("#N canvas 0 0 100 100 12;{}",control.source)).ok();if let Some(parsed)=parsed{if let Some(data)=parsed.data.get(&0){patch.data.insert(index,data.clone());}if let Some(trailing)=parsed.trailing.get(&0){patch.trailing.insert(index,trailing.clone());}}if let Some(child)=self.children.iter().find(|c|c.owner==control.id){patch.children.insert(index,child.patch());}patch.ids.push(control.id);patch.nodes.push(node.clone());}}for wire in &self.wires{if let(Some(from),Some(to))=(patch.ids.iter().position(|id|*id==wire.from),patch.ids.iter().position(|id|*id==wire.to)){patch.wires.push(crate::model::Wire{from,to,outlet:wire.outlet,inlet:wire.inlet});}}patch}
}
