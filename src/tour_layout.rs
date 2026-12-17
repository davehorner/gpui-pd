//! Screen-space callouts shared by narration and model-wait annotations.
pub(crate) type Rect = [f32; 4];
pub(crate) type Segment = [[f32; 2]; 2];
#[derive(Clone, Debug)]
pub(crate) struct Placement { pub rect: Rect, pub lines: Vec<String> }
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub(crate) struct SourceStrip {pub overlay:bool,pub below:bool,pub height:f32}
/// Prefer a clear edge opposite the focus. Otherwise reserve a real layout row.
pub(crate) fn source_strip(view:Rect,height:f32,anchor:Rect,objects:&[Rect],wires:&[Segment])->SourceStrip{
    let below=anchor[1]+anchor[3]/2.<view[1]+view[3]/2.;
    for below in [below,!below]{
        let rect=[view[0],if below{view[1]+view[3]-height}else{view[1]},view[2],height];
        if contains(view,rect)&&objects.iter().all(|r|!overlaps(inflate(rect,5.),*r))&&wires.iter().all(|s|!crosses(inflate(rect,4.),*s)){
            return SourceStrip{overlay:true,below,height};
        }
    }
    SourceStrip{overlay:false,below,height}
}

fn overlaps(a: Rect, b: Rect) -> bool {
    a[0] < b[0]+b[2] && a[0]+a[2] > b[0] && a[1] < b[1]+b[3] && a[1]+a[3] > b[1]
}
fn inflate(r: Rect, n: f32) -> Rect { [r[0]-n,r[1]-n,r[2]+2.*n,r[3]+2.*n] }
fn contains(outer: Rect, inner: Rect) -> bool {
    inner[0]>=outer[0] && inner[1]>=outer[1] && inner[0]+inner[2]<=outer[0]+outer[2] && inner[1]+inner[3]<=outer[1]+outer[3]
}
// Clip the actual wire segment, rather than excluding its entire bounding box.
fn crosses(r: Rect, [a,b]: Segment) -> bool {
    let mut lo=0_f32;let mut hi=1_f32;
    for i in 0..2 {
        let d=b[i]-a[i];
        if d.abs()<0.0001 { if a[i]<r[i] || a[i]>r[i]+r[i+2] {return false;} }
        else { let x=(r[i]-a[i])/d;let y=(r[i]+r[i+2]-a[i])/d;lo=lo.max(x.min(y));hi=hi.min(x.max(y));if lo>hi{return false;} }
    }
    true
}
/// Prefer space in visible Pd documents; the sidebar is a fallback for crowded canvases.
pub(crate) fn assistant_area(document:Option<Rect>,sidebar:Option<Rect>,controls:bool)->Option<Rect>{
    let fits=|r:&Rect|r[2]>=200.&&r[3]>=170.&&(!controls||(r[2]>=480.&&r[3]>=190.)||r[3]>=340.);
    document.filter(fits).or(sidebar)
}
/// Maximize the readable conversation area, rather than trying capped box sizes.
/// Occupancy uses actual segments and a bounded grid, so large patches stay cheap.
pub(crate) fn largest_box(view:Rect,anchor:Rect,objects:&[Rect],wires:&[Segment],previous:Option<Rect>)->Option<Rect>{
    if view[2]<120.||view[3]<150.{return None;}
    let (cols,rows)=(40,30);let dx=view[2]/cols as f32;let dy=view[3]/rows as f32;
    let mut heights=vec![0_usize;cols];let mut best:Option<(f32,f32,Rect)>=None;
    for row in 0..rows{
        for col in 0..cols{
            let cell=[view[0]+col as f32*dx,view[1]+row as f32*dy,dx,dy];
            let blocked=objects.iter().any(|r|overlaps(inflate(cell,6.),*r))||wires.iter().any(|s|crosses(inflate(cell,4.),*s));
            heights[col]=if blocked{0}else{heights[col]+1};
        }
        // Every maximal rectangle ending on this row is an interval in the histogram.
        for left in 0..cols{
            let mut height=usize::MAX;
            for right in left..cols{
                height=height.min(heights[right]);if height==0{break;}
                let x=view[0]+left as f32*dx;let y=view[1]+(row+1-height) as f32*dy;
                // Stay inside the viewport despite accumulated fractional grid rounding.
                let rect=[x,y,((right+1-left) as f32*dx).min(view[0]+view[2]-x)-0.001,(height as f32*dy).min(view[1]+view[3]-y)-0.001];
                if rect[2]<120.||rect[3]<150.{continue;}
                let area=rect[2]*rect[3];
                let distance=(rect[0]+rect[2]/2.-anchor[0]-anchor[2]/2.).hypot(rect[1]+rect[3]/2.-anchor[1]-anchor[3]/2.)+previous.map(|p|(p[0]-rect[0]).hypot(p[1]-rect[1])*0.1).unwrap_or(0.);
                if best.is_none_or(|p|area>p.0+0.5||(area-p.0).abs()<=0.5&&distance<p.1){best=Some((area,distance,rect));}
            }
        }
    }
    best.map(|p|p.2)
}
pub(crate) fn wrap(text: &str, width: f32, font: f32) -> Vec<String> {
    let columns=((width-12.)/(font*0.63)).floor().max(1.) as usize;
    let mut lines=Vec::new();let mut line=String::new();let mut count=0;
    for word in text.split_whitespace() {
        let n=word.chars().count();
        if count>0 && count+1+n>columns {lines.push(std::mem::take(&mut line));count=0;}
        for ch in word.chars() {
            if count==columns {lines.push(std::mem::take(&mut line));count=0;}
            line.push(ch);count+=1;
        }
        if count<columns {line.push(' ');count+=1;}
    }
    if !line.trim().is_empty(){lines.push(line.trim_end().to_owned());}
    lines
}
/// Return only collision-free placements. A crowded canvas uses a separate row.
pub(crate) fn place(text: &str, font: f32, viewport: Rect, anchor: Rect, objects: &[Rect], wires: &[Segment], previous: Option<Rect>) -> Option<Placement> {
    if viewport[2]<40. || viewport[3]<font*1.3+12. {return None;}
    let safe=|r:Rect| contains(viewport,r) && objects.iter().all(|o|!overlaps(inflate(r,6.),*o)) && wires.iter().all(|s|!crosses(inflate(r,4.),*s));
    let distance=|r:Rect| {
        let dx=(anchor[0]-r[0]-r[2]).max(r[0]-anchor[0]-anchor[2]).max(0.);
        let dy=(anchor[1]-r[1]-r[3]).max(r[1]-anchor[1]-anchor[3]).max(0.);
        dx.hypot(dy)
    };
    let mut best:Option<(f32,Placement)>=None;
    let natural=(text.chars().count() as f32*font*0.63+12.).max(40.);
    let mut widths=vec![viewport[2].min(420.).min(natural),viewport[2].min(320.).min(natural),viewport[2].min(220.).min(natural),viewport[2].min(140.).min(natural)];
    widths.dedup_by(|a,b|(*a-*b).abs()<1.);
    for width in widths {
        let lines=wrap(text,width,font);let height=lines.len() as f32*font*1.3+12.;
        if height>viewport[3]{continue;}
        let mut xs=vec![anchor[0],anchor[0]+anchor[2]+14.,anchor[0]-width-14.,anchor[0]+(anchor[2]-width)/2.,viewport[0],viewport[0]+viewport[2]-width];
        let mut ys=vec![anchor[1]+anchor[3]+14.,anchor[1]-height-14.,anchor[1],viewport[1],viewport[1]+viewport[3]-height];
        // Object edges expose narrow gaps that a regular grid can miss.
        for r in objects.iter().filter(|r|overlaps(**r,viewport)){xs.extend([r[0]-width-7.,r[0]+r[2]+7.]);ys.extend([r[1]-height-7.,r[1]+r[3]+7.]);}
        if let Some(r)=previous{xs.insert(0,r[0]);ys.insert(0,r[1]);}
        // Bound work on large help canvases; include a coarse viewport sweep.
        xs.truncate(32);ys.truncate(32);
        for i in 0..=8{xs.push(viewport[0]+(viewport[2]-width)*i as f32/8.);ys.push(viewport[1]+(viewport[3]-height)*i as f32/8.);}
        for &x in &xs {for &y in &ys {
            let rect=[x,y,width,height];if !safe(rect){continue;}
            let stability=previous.map(|p|((p[0]-x).hypot(p[1]-y)*0.2).min(40.)).unwrap_or(0.);
            let score=distance(rect)+stability+lines.len().saturating_sub(3) as f32*8.;
            if best.as_ref().is_none_or(|b|score<b.0){best=Some((score,Placement{rect,lines:lines.clone()}));}
        }}
    }
    best.map(|b|b.1)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn conversation_grows_to_fill_clear_space_without_crossing_wires(){
        let view=[8.,8.,984.,584.];let objects=[[10.,30.,80.,200.]];
        let p=largest_box(view,objects[0],&objects,&[],None).unwrap();
        assert!(p[2]>800.&&p[3]>550.,"{p:?}");
        assert!(contains(view,p)&&objects.iter().all(|o|!overlaps(inflate(p,6.),*o)));
        let wires=[[[500.,0.],[500.,600.]]];
        let p=largest_box(view,objects[0],&objects,&wires,None).unwrap();
        assert!(!crosses(inflate(p,4.),wires[0]));
        let small=largest_box([0.,0.,320.,500.],[0.;4],&[],&[],None).unwrap();
        assert!(small[2]>300.&&small[3]>490.);
    }
    #[test]
    fn conversation_box_avoids_patch_geometry_and_narration(){
        let occupied=[[10.,20.,80.,25.],[110.,70.,100.,40.]];
        let wires=[[[50.,45.],[210.,250.]]];
        let rect=largest_box([8.,8.,584.,384.],occupied[0],&occupied,&wires,None).unwrap();
        assert!(occupied.iter().all(|o|!overlaps(inflate(rect,6.),*o)));
        assert!(wires.iter().all(|s|!crosses(inflate(rect,4.),*s)));
        assert_eq!(largest_box([8.,8.,584.,384.],occupied[0],&[[0.,0.,600.,400.]],&[],None),None);
    }
    #[test]
    fn source_moves_above_below_or_into_a_row_to_keep_the_patch_clear(){
        let view=[0.,0.,400.,300.];
        let above=source_strip(view,40.,[30.,200.,20.,20.],&[[30.,200.,20.,20.]],&[]);
        assert!(above.overlay&&!above.below);
        let below=source_strip(view,40.,[30.,20.,20.,20.],&[[30.,20.,20.,20.]],&[]);
        assert!(below.overlay&&below.below);
        assert!(!source_strip(view,40.,[30.,20.,20.,20.],&[[0.,0.,400.,300.]],&[]).overlay);
    }
    #[test]
    fn near_target_without_covering_objects_or_diagonal_wires(){
        let objects=[[180.,100.,70.,30.],[160.,160.,240.,70.]];
        let wires=[[[0.,0.],[600.,400.]],[[215.,130.],[215.,350.]]];
        let p=place("This trigger starts the oscillator.",12.,[8.,8.,584.,384.],objects[0],&objects,&wires,None).unwrap();
        assert!(contains([8.,8.,584.,384.],p.rect));
        assert!(objects.iter().all(|r|!overlaps(inflate(p.rect,6.),*r)));
        assert!(wires.iter().all(|s|!crosses(inflate(p.rect,4.),*s)));
        assert!((p.rect[0]-180.).hypot(p.rect[1]-100.)<300.);
    }
    #[test]
    fn crowded_view_uses_separate_row_and_wrapping_preserves_text(){
        assert!(place("Thinking...",12.,[0.,0.,300.,200.],[30.,30.,20.,20.],&[[0.,0.,300.,200.]],&[],None).is_none());
        let text="A long explanation withaverylongwordthatmustwrap and Unicode café.";
        let lines=wrap(text,100.,12.);
        assert!(lines.iter().all(|s|s.chars().count()<=11));
        assert_eq!(lines.concat().chars().filter(|c|!c.is_whitespace()).collect::<String>(),text.chars().filter(|c|!c.is_whitespace()).collect::<String>());
    }
    #[test]
    fn stable_visible_placement_with_offscreen_anchor_and_reserved_overlays(){
        let view=[8.,100.,284.,180.];
        let p=place("Thinking...",12.,view,[-500.,-500.,20.,20.],&[],&[],None).unwrap();
        assert!(contains(view,p.rect));
        let q=place("Thinking...",12.,view,[-500.,-500.,20.,20.],&[],&[],Some(p.rect)).unwrap();
        assert_eq!(q.rect,p.rect);
    }
}

/// Visible geometry only: off-canvas wires must not occupy sidebar whitespace.
pub(crate) fn intersection(a:Rect,b:Rect)->Option<Rect>{let x=a[0].max(b[0]);let y=a[1].max(b[1]);let right=(a[0]+a[2]).min(b[0]+b[2]);let bottom=(a[1]+a[3]).min(b[1]+b[3]);(right>x&&bottom>y).then_some([x,y,right-x,bottom-y])}
pub(crate) fn clip_segment(r:Rect,[a,b]:Segment)->Option<Segment>{
 let mut lo=0_f32;let mut hi=1_f32;
 for i in 0..2{let d=b[i]-a[i];if d.abs()<0.0001{if a[i]<r[i]||a[i]>r[i]+r[i+2]{return None;}}else{let x=(r[i]-a[i])/d;let y=(r[i]+r[i+2]-a[i])/d;lo=lo.max(x.min(y));hi=hi.min(x.max(y));if lo>hi{return None;}}}
 Some([[a[0]+(b[0]-a[0])*lo,a[1]+(b[1]-a[1])*lo],[a[0]+(b[0]-a[0])*hi,a[1]+(b[1]-a[1])*hi]])
}
pub(crate) fn clamp_overlay(position:[f32;2],size:[f32;2],view:Rect)->[f32;2]{[position[0].clamp(view[0],(view[0]+view[2]-size[0]).max(view[0])),position[1].clamp(view[1],(view[1]+view[3]-size[1]).max(view[1]))]}
#[cfg(test)]mod floating_tests{
 #[test]fn sidebar_whitespace_can_be_used_and_manual_drag_stays_on_screen(){
  let view=[0.,30.,1000.,670.];let objects=[[0.,30.,250.,180.],[270.,30.,730.,670.]];
  let r=super::largest_box(view,[500.,200.,20.,20.],&objects,&[],None).unwrap();assert!(r[0]+r[2]<=270.&&r[1]>=210.,"{r:?}");
  assert_eq!(super::clamp_overlay([2000.,-100.],[300.,200.],view),[700.,30.]);
  assert_eq!(super::clip_segment([250.,0.,250.,500.],[[0.,100.],[400.,100.]]),Some([[250.,100.],[400.,100.]]));
 }
}

/// Prefer the sidebar's free tail. In a crowded workspace its navigation is a
/// softer obstacle than patch controls; leave its top controls accessible.
pub(crate) fn sidebar_assistant_area(view:Rect,width:f32,bottom:f32,controls:bool)->Option<Rect>{
 if width<180.||view[3]<260.{return None;}
 let top=(view[1]+72.).min(view[1]+view[3]-220.);let end=view[1]+view[3];
 let minimum=if controls{360.}else{260.};let height=(end-(bottom+8.).max(top)).max(minimum).min(end-top);
 Some([view[0],(bottom+8.).max(top).min(end-height),(width-view[0]-8.).max(160.),height])
}
#[cfg(test)]mod sidebar_area_tests{
 #[test]fn uses_free_sidebar_space_and_still_uses_it_when_navigation_is_tall(){
  let view=[8.,32.,1264.,660.];let free=super::sidebar_assistant_area(view,220.,250.,false).unwrap();assert!(free[0]+free[2]<=220.);assert!(free[1]>250.);
  let crowded=super::sidebar_assistant_area(view,220.,650.,true).unwrap();assert_eq!(crowded[0],8.);assert!(crowded[1]>=104.);assert!(crowded[1]+crowded[3]<=692.);assert!(super::sidebar_assistant_area(view,0.,0.,false).is_none());
 }
}

#[cfg(test)]mod assistant_area_tests{
 #[test]fn document_whitespace_wins_and_crowded_documents_use_sidebar(){
  let document=[240.,160.,650.,450.];let sidebar=[8.,200.,220.,550.];assert_eq!(super::assistant_area(Some(document),Some(sidebar),true),Some(document));
  assert_eq!(super::assistant_area(Some([240.,160.,150.,200.]),Some(sidebar),true),Some(sidebar));
  assert_eq!(super::assistant_area(Some([240.,160.,300.,200.]),None,false),Some([240.,160.,300.,200.]));
 }
}
