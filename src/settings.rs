//! Editor preferences, separate from patch and assistant recordings.
use serde::{Deserialize,Serialize};
#[derive(Clone,Copy,Debug,Default,PartialEq,Serialize,Deserialize)]
#[serde(rename_all="kebab-case")]
pub(crate) enum LastDocument{Catalog,Blank,#[default]BlankAndCatalog}
impl LastDocument{
 pub fn label(self)->&'static str{match self{Self::Catalog=>"Catalog",Self::Blank=>"Blank document",Self::BlankAndCatalog=>"Blank document and catalog"}}
 pub fn catalog(self)->bool{self!=Self::Blank}
 pub fn blank(self)->bool{self!=Self::Catalog}
}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(default,deny_unknown_fields)]
pub(crate) struct Preferences {pub version:u32,pub quick_prompts:Vec<String>,pub voice_enabled:bool,pub auto_yes:bool,pub last_document:LastDocument,pub focused_overview_percent:u8,pub assistant_pointers:u8,pub assistant_follow_zoom_percent:u16,pub assistant_timeout_minutes:u16}
impl Default for Preferences {
    fn default()->Self{Self{version:1,quick_prompts:vec!["Show me something".into(),"Keep going".into(),"Explain this".into(),"Show me around".into(),"What next?".into(),"Check for errors".into(),"Try another approach".into()],voice_enabled:true,auto_yes:false,last_document:LastDocument::default(),focused_overview_percent:20,assistant_pointers:2,assistant_follow_zoom_percent:100,assistant_timeout_minutes:60}}
}
impl Preferences {
    pub fn primary_prompt(&self,followup:bool)->&str{self.quick_prompts.get(usize::from(followup)).map(String::as_str).unwrap_or(if followup{"Keep going"}else{"Show me something"})}
    pub fn validate(&mut self)->Result<(),String>{
        if self.assistant_timeout_minutes>1440{return Err("Assistant time limit must be 0 (unlimited) or 1 to 1440 minutes".into());}
        if !(1..=8).contains(&self.assistant_pointers){return Err("Assistant pointers must be between 1 and 8".into());}
        if !(50..=200).contains(&self.assistant_follow_zoom_percent){return Err("Pointer follow zoom must be between 50 and 200 percent".into());}
        if self.focused_overview_percent>50{return Err("Focused overview must be between 0 and 50 percent".into());}
        if self.version!=1{return Err("Unsupported settings version".into());}
        if self.quick_prompts.len()>20{return Err("Use at most 20 quick prompts".into());}
        let mut seen=std::collections::HashSet::new();
        self.quick_prompts=self.quick_prompts.iter().map(|s|s.trim().to_owned()).filter(|s|!s.is_empty()).collect();
        for s in &self.quick_prompts{if s.chars().count()>120||s.chars().any(char::is_control){return Err("Each quick prompt must be one line of at most 120 characters".into());}if !seen.insert(s.to_lowercase()){return Err("Quick prompts must be unique".into());}}
        Ok(())
    }
    pub fn parse(text:&str)->Result<Self,String>{let mut s:Self=serde_json::from_str(text).map_err(|e|e.to_string())?;if s.quick_prompts==["Explain this","Show me around","What next?","Check for errors","Try another approach"]{s.quick_prompts=Self::default().quick_prompts;}s.validate()?;Ok(s)}
}
#[cfg(not(target_family="wasm"))]
pub(crate) fn path()->std::path::PathBuf{
    let root=std::env::var_os("APPDATA").or_else(||std::env::var_os("XDG_CONFIG_HOME")).map(std::path::PathBuf::from).unwrap_or_else(||{
        let home=std::env::var_os("HOME").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir);
        if cfg!(target_os="macos"){home.join("Library/Application Support")}else{home.join(".config")}
    });root.join("gpui-pd/settings.json")
}
#[cfg(not(target_family="wasm"))]
pub(crate) fn read()->Result<Option<String>,String>{read_path(&path())}
#[cfg(not(target_family="wasm"))]
pub(crate) fn write(text:&str)->Result<(),String>{write_path(&path(),text)}
#[cfg(not(target_family="wasm"))]
pub(crate) fn read_path(path:&std::path::Path)->Result<Option<String>,String>{
    match std::fs::read_to_string(path){Ok(s)=>Ok(Some(s)),Err(e)if e.kind()==std::io::ErrorKind::NotFound=>Ok(None),Err(e)=>Err(e.to_string())}
}
#[cfg(not(target_family="wasm"))]
pub(crate) fn write_path(path:&std::path::Path,text:&str)->Result<(),String>{
    Preferences::parse(text)?;
    std::fs::create_dir_all(path.parent().ok_or("Missing settings directory")?).map_err(|e|e.to_string())?;
    let temporary=path.with_extension(format!("{}.tmp",std::process::id()));
    std::fs::write(&temporary,text).map_err(|e|e.to_string())?;
    std::fs::rename(&temporary,path).map_err(|e|e.to_string())
}
#[cfg(target_family="wasm")]
#[wasm_bindgen::prelude::wasm_bindgen(inline_js="export function readPdSettings(){return localStorage.getItem('gpui-pd/settings/v1:'+location.pathname)||'';} export function writePdSettings(text){localStorage.setItem('gpui-pd/settings/v1:'+location.pathname,text);}")]
extern "C"{
    #[wasm_bindgen::prelude::wasm_bindgen(catch)] fn readPdSettings()->Result<String,wasm_bindgen::JsValue>;
    #[wasm_bindgen::prelude::wasm_bindgen(catch)] fn writePdSettings(text:&str)->Result<(),wasm_bindgen::JsValue>;
}
#[cfg(target_family="wasm")]
pub(crate) fn read()->Result<Option<String>,String>{readPdSettings().map(|s|if s.is_empty(){None}else{Some(s)}).map_err(|e|format!("Settings storage: {e:?}"))}
#[cfg(target_family="wasm")]
pub(crate) fn write(text:&str)->Result<(),String>{Preferences::parse(text)?;writePdSettings(text).map_err(|e|format!("Settings storage: {e:?}"))}

use gpui_kit::{prelude::*,*};
use gpui_kit::component::{StyledExt,WindowExt,button::Button,checkbox::Checkbox,input::{Textarea,TextareaState}};
struct SettingsView {editor:Entity<crate::Editor>,phrases:Entity<TextareaState>,voice:bool,auto_yes:bool,last_document:LastDocument,focused_overview_percent:u8,assistant_pointers:u8,assistant_follow_zoom_percent:u16,assistant_timeout_minutes:u16,error:Option<String>}
impl SettingsView {
    fn save(&mut self,cx:&mut Context<Self>)->bool{
        let mut prefs=Preferences{quick_prompts:self.phrases.read(cx).value().lines().map(str::to_owned).collect(),voice_enabled:self.voice,auto_yes:self.auto_yes,last_document:self.last_document,focused_overview_percent:self.focused_overview_percent,assistant_pointers:self.assistant_pointers,assistant_follow_zoom_percent:self.assistant_follow_zoom_percent,assistant_timeout_minutes:self.assistant_timeout_minutes,..Default::default()};
        let result=prefs.validate().and_then(|_|self.editor.read(cx).host_bridge.save_settings(&serde_json::to_string_pretty(&prefs).unwrap()));
        match result{Ok(())=>{self.editor.update(cx,|e,cx|{e.preferences=prefs;crate::speech::configure(e.preferences.voice_enabled);cx.notify();});true},Err(error)=>{self.error=Some(error);cx.notify();false}}
    }
}
impl Render for SettingsView {
    fn render(&mut self,window:&mut Window,cx:&mut Context<Self>)->impl IntoElement{
        div().id("general-settings-body").v_flex().gap_3().min_w_0().max_h(px((f32::from(window.viewport_size().height)-180.).max(140.))).overflow_y_scroll()
            .child(div().font_bold().child("General"))
            .child("When the last document is closed")
            .child(gpui_kit::component::button::DropdownButton::new("settings-last-document").menu_accessibility_label("When the last document is closed").button(Button::new("settings-last-document-value").label(self.last_document.label()))
                .dropdown_menu({let owner=cx.entity().downgrade();let current=self.last_document;move|mut menu,_,_|{for value in [LastDocument::Catalog,LastDocument::Blank,LastDocument::BlankAndCatalog]{let owner=owner.clone();menu=menu.item(gpui_kit::component::menu::PopupMenuItem::new(value.label()).checked(current==value).on_click(move|_,_,cx|{let _=owner.update(cx,|s,cx|{s.last_document=value;cx.notify();});}));}menu}}))
            .child("Split overview beneath a focused document")
            .child(gpui_kit::component::button::DropdownButton::new("settings-focused-overview").menu_accessibility_label("Focused document overview size").button(Button::new("settings-focused-overview-value").label(if self.focused_overview_percent==0{"Hidden".into()}else{format!("{}% of the view",self.focused_overview_percent)}))
                .dropdown_menu({let owner=cx.entity().downgrade();let current=self.focused_overview_percent;move|mut menu,_,_|{for value in [0u8,10,15,20,25,30,40,50]{let owner=owner.clone();menu=menu.item(gpui_kit::component::menu::PopupMenuItem::new(if value==0{"Hidden".into()}else{format!("{value}%")}).checked(current==value).on_click(move|_,_,cx|{let _=owner.update(cx,|s,cx|{s.focused_overview_percent=value;cx.notify();});}));}menu}}))
            .child(div().font_bold().child("Assistant"))
            .child("Assistant time limit per request")
            .child(gpui_kit::component::button::DropdownButton::new("settings-assistant-timeout").button(Button::new("settings-assistant-timeout-value").label(if self.assistant_timeout_minutes==0{"No time limit".into()}else{format!("{} minutes",self.assistant_timeout_minutes)})).dropdown_menu({let owner=cx.entity().downgrade();let current=self.assistant_timeout_minutes;move|mut menu,_,_|{for value in [1u16,5,10,15,30,60,120,240,480,1440,0]{let owner=owner.clone();menu=menu.item(gpui_kit::component::menu::PopupMenuItem::new(if value==0{"No time limit".into()}else{format!("{value} minutes")}).checked(current==value).on_click(move|_,_,cx|{let _=owner.update(cx,|s,cx|{s.assistant_timeout_minutes=value;cx.notify();});}));}menu}}))
            .child("Assistant pointers (independent documents)")
            .child(gpui_kit::component::button::DropdownButton::new("settings-assistant-pointers").button(Button::new("settings-assistant-pointers-value").label(self.assistant_pointers.to_string())).dropdown_menu({let owner=cx.entity().downgrade();let current=self.assistant_pointers;move|mut menu,_,_|{for value in 1..=8u8{let owner=owner.clone();menu=menu.item(gpui_kit::component::menu::PopupMenuItem::new(value.to_string()).checked(current==value).on_click(move|_,_,cx|{let _=owner.update(cx,|s,cx|{s.assistant_pointers=value;cx.notify();});}));}menu}}))
            .child("Pointer follow zoom")
            .child(gpui_kit::component::button::DropdownButton::new("settings-assistant-zoom").button(Button::new("settings-assistant-zoom-value").label(format!("{}%",self.assistant_follow_zoom_percent))).dropdown_menu({let owner=cx.entity().downgrade();let current=self.assistant_follow_zoom_percent;move|mut menu,_,_|{for value in [50u16,75,100,125,150,200]{let owner=owner.clone();menu=menu.item(gpui_kit::component::menu::PopupMenuItem::new(format!("{value}%")).checked(current==value).on_click(move|_,_,cx|{let _=owner.update(cx,|s,cx|{s.assistant_follow_zoom_percent=value;cx.notify();});}));}menu}}))

            .child(Checkbox::new("settings-voice").label("Read aloud with the device voice").checked(self.voice).on_click(cx.listener(|s,checked:&bool,_,cx|{s.voice=*checked;cx.notify();})))
            .child(Checkbox::new("settings-auto-yes").label("Automatically answer Yes to assistant follow-up questions").checked(self.auto_yes).on_click(cx.listener(|s,checked:&bool,_,cx|{s.auto_yes=*checked;cx.notify();})))
            .child("Quick prompts — one per line")
            .child(Textarea::new(&self.phrases).h(px(200.)).w_full())
            .child(div().text_xs().child("Line 1 is the starting button prompt. After it is sent, the button uses line 2. All prompts also appear in the dropdown (up to 20)."))
            .when_some(self.error.clone(),|d,error|d.child(div().text_color(rgb(0xb91c1c)).child(error)))
    }
}
pub(crate) fn show(editor:Entity<crate::Editor>,window:&mut Window,cx:&mut App){
    let width=(f32::from(window.viewport_size().width)-32.).clamp(240.,500.);
    let prefs=editor.read(cx).host_bridge.load_settings().ok().flatten().and_then(|s|Preferences::parse(&s).ok()).unwrap_or_else(||editor.read(cx).preferences.clone());
    let field=cx.new(|cx|TextareaState::new(window,cx).rows(7));field.update(cx,|field,cx|field.set_value(prefs.quick_prompts.join("\n"),window,cx));
    let view=cx.new(|_|SettingsView{editor,phrases:field,voice:prefs.voice_enabled,auto_yes:prefs.auto_yes,last_document:prefs.last_document,focused_overview_percent:prefs.focused_overview_percent,assistant_pointers:prefs.assistant_pointers,assistant_follow_zoom_percent:prefs.assistant_follow_zoom_percent,assistant_timeout_minutes:prefs.assistant_timeout_minutes,error:None});
    window.open_dialog(cx,move|dialog,_,_|{let save=view.clone();dialog.title("Settings").w(px(width)).child(view.clone()).footer(div().h_flex().justify_end().gap_2()
        .child(Button::new("settings-cancel").label("Cancel").on_click(|_,window,cx|window.close_dialog(cx)))
        .child(Button::new("settings-save").label("Save").on_click(move|_,window,cx|{if save.update(cx,|s,cx|s.save(cx)){window.close_dialog(cx);}}))) });
}
#[cfg(test)]
mod tests{
    use super::{Preferences,read_path,write_path};
    #[test]fn assistant_time_limit_defaults_to_one_hour_and_supports_a_day_or_unlimited(){assert_eq!(Preferences::parse("{}").unwrap().assistant_timeout_minutes,60);for minutes in [0,1,10,60,240,1440]{let p=Preferences::parse(&format!(r#"{{"assistant_timeout_minutes":{minutes}}}"#)).unwrap();assert_eq!(Preferences::parse(&serde_json::to_string(&p).unwrap()).unwrap().assistant_timeout_minutes,minutes);}assert!(Preferences::parse(r#"{"assistant_timeout_minutes":1441}"#).is_err());}
    #[test]fn pointer_count_and_readable_zoom_persist_and_reject_out_of_range_values(){
        let old=Preferences::parse("{}").unwrap();assert_eq!(old.assistant_pointers,2);assert_eq!(old.assistant_follow_zoom_percent,100);
        for count in [1,2,8]{let p=Preferences::parse(&format!(r#"{{"assistant_pointers":{count},"assistant_follow_zoom_percent":125}}"#)).unwrap();assert_eq!(Preferences::parse(&serde_json::to_string(&p).unwrap()).unwrap(),p);}
        for bad in [r#"{"assistant_pointers":0}"#,r#"{"assistant_pointers":9}"#,r#"{"assistant_follow_zoom_percent":49}"#,r#"{"assistant_follow_zoom_percent":201}"#]{assert!(Preferences::parse(bad).is_err());}
    }
    #[test]fn starting_and_followup_prompts_are_configurable_and_legacy_defaults_upgrade(){
        let old=r#"{"version":1,"voice_enabled":true,"quick_prompts":["Explain this","Show me around","What next?","Check for errors","Try another approach"]}"#;
        let defaults=Preferences::parse(old).unwrap();assert_eq!(defaults.primary_prompt(false),"Show me something");assert_eq!(defaults.primary_prompt(true),"Keep going");assert!(!defaults.auto_yes);
        let custom=Preferences::parse(r#"{"quick_prompts":["Demonstrate this","Continue"],"auto_yes":true}"#).unwrap();assert_eq!(custom.primary_prompt(false),"Demonstrate this");assert_eq!(custom.primary_prompt(true),"Continue");assert!(custom.auto_yes);
    }
    #[test]fn validates_and_round_trips_preferences(){let mut p=Preferences::default();p.voice_enabled=false;p.quick_prompts=vec!["  Try again  ".into()];p.validate().unwrap();assert_eq!(p.quick_prompts,["Try again"]);assert_eq!(Preferences::parse(&serde_json::to_string(&p).unwrap()).unwrap(),p);p.quick_prompts.push("try again".into());assert!(p.validate().is_err());}
    #[cfg(not(target_family="wasm"))]
    #[test]fn persists_without_changing_process_preferences(){let dir=std::env::temp_dir().join(format!("gpui-pd-settings-{}",uuid::Uuid::new_v4()));let path=dir.join("settings.json");let mut p=Preferences::default();p.quick_prompts=vec!["Continue the tour".into()];write_path(&path,&serde_json::to_string(&Preferences::default()).unwrap()).unwrap();write_path(&path,&serde_json::to_string(&p).unwrap()).unwrap();assert_eq!(Preferences::parse(&read_path(&path).unwrap().unwrap()).unwrap(),p);std::fs::remove_file(path).unwrap();std::fs::remove_dir(dir).unwrap();}
}

#[cfg(test)]mod general_tests{
 #[test]fn focused_overview_size_is_persistent_and_validated(){
  use super::Preferences;
  assert_eq!(Preferences::parse("{}").unwrap().focused_overview_percent,20);
  for percent in [0,10,20,50]{let value=Preferences::parse(&format!("{{\"focused_overview_percent\":{percent}}}")).unwrap();assert_eq!(value.focused_overview_percent,percent);assert_eq!(Preferences::parse(&serde_json::to_string(&value).unwrap()).unwrap(),value);}
  assert!(Preferences::parse(r#"{"focused_overview_percent":51}"#).is_err());
 }
 #[test]fn last_document_choices_round_trip_and_old_settings_keep_default(){
  use super::{Preferences,LastDocument};
  assert_eq!(Preferences::parse("{}").unwrap().last_document,LastDocument::BlankAndCatalog);
  for (name,catalog,blank)in [("catalog",true,false),("blank",false,true),("blank-and-catalog",true,true)]{
   let value=Preferences::parse(&format!("{{\"last_document\":\"{name}\"}}")).unwrap();assert_eq!(value.last_document.catalog(),catalog);assert_eq!(value.last_document.blank(),blank);assert_eq!(Preferences::parse(&serde_json::to_string(&value).unwrap()).unwrap(),value);
  }
  assert!(Preferences::parse(r#"{"last_document":"invalid"}"#).is_err());
 }
}
