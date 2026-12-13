//! Raw bindings to the pinned upstream Pd embedding API.
//! Enable `native` to compile the vendored C sources. WASM uses the separate
//! Emscripten module packaged by pd-runtime, rather than linking incompatible ABIs.
#[cfg(all(feature = "native", not(target_family = "wasm")))]
use std::ffi::{c_char, c_int, c_void};
pub const REVISION: &str = include_str!("pure-data-revision.txt");
pub const BLOCK_SIZE: usize = 64;
#[cfg(feature="ext-else")]
include!(concat!(env!("OUT_DIR"),"/else_assets.rs"));

#[cfg(all(feature = "native", not(target_family = "wasm")))]
unsafe extern "C" {
    pub fn libpd_init() -> c_int;
    pub fn sys_onloadlist(classname:*const c_char)->c_int;
    pub fn sys_putonloadlist(classname:*const c_char);
    #[cfg(feature="ext-cyclone")]
    pub fn gpui_cyclone_setup();
    #[cfg(feature="ext-else")]
    pub fn gpui_else_setup();
    pub fn bob_tilde_setup();
    pub fn gpui_js_setup();
    #[cfg(feature="media-gstreamer")]
    pub fn gpui_gstreamer_setup();
    #[cfg(feature="media-gstreamer")]
    pub fn gpui_media_decoder(decode:Option<unsafe extern "C" fn(*const c_char,*mut *mut f32,*mut usize,*mut c_int,*mut c_int,*mut c_char,usize)->c_int>,release:Option<unsafe extern "C" fn(*mut f32,usize)>);
    pub fn gpui_pd_child_setup();
    pub fn lrshift_tilde_setup();
    pub fn libpd_set_printhook(hook:Option<unsafe extern "C" fn(*const c_char)>);
    pub fn libpd_init_audio(inputs: c_int, outputs: c_int, sample_rate: c_int) -> c_int;
    pub fn libpd_new_instance() -> *mut c_void;
    pub fn libpd_set_instance(instance: *mut c_void);
    pub fn libpd_main_instance() -> *mut c_void;
    pub fn libpd_free_instance(instance: *mut c_void);
    pub fn libpd_openfile(name: *const c_char, directory: *const c_char) -> *mut c_void;
    pub fn libpd_closefile(patch: *mut c_void);
    pub fn libpd_getdollarzero(patch: *mut c_void) -> c_int;
    pub fn libpd_process_float(ticks: c_int, input: *const f32, output: *mut f32) -> c_int;
    pub fn libpd_bang(receiver: *const c_char) -> c_int;
    pub fn libpd_float(receiver: *const c_char, value: f32) -> c_int;
    pub fn libpd_start_message(length: c_int) -> c_int;
    pub fn libpd_add_float(value: f32);
    pub fn libpd_add_symbol(value:*const c_char);
    pub fn libpd_this_instance()->*mut c_void;
    pub fn libpd_bind(receiver:*const c_char)->*mut c_void;
    pub fn libpd_unbind(binding:*mut c_void);
    pub fn libpd_set_banghook(hook:Option<unsafe extern "C" fn(*const c_char)>);
    pub fn libpd_set_floathook(hook:Option<unsafe extern "C" fn(*const c_char,f32)>);
    pub fn libpd_symbol(receiver:*const c_char,value:*const c_char)->c_int;
    pub fn libpd_add_to_search_path(path:*const c_char);
    pub fn gpui_pd_context_new()->*mut c_void;
    pub fn gpui_pd_output_level(root:*mut c_void,level:f32)->c_int;
    pub fn gpui_pd_context_select(context:*mut c_void,root:*mut c_void);
    pub fn gpui_pd_context_free(context:*mut c_void);
    pub fn gpui_pd_editor_reset();
    pub fn libpd_exists(receiver:*const std::ffi::c_char)->std::ffi::c_int;
    pub fn gpui_pd_gop_reset();
    pub fn gpui_pd_canvas_focus(id:u32,active:c_int);
    pub fn gpui_pd_canvas_state(id:u32,active:c_int,visible:c_int,editing:c_int,x:f32,y:f32,width:f32,height:f32);
    pub fn gpui_pd_canvas_mouse(id:u32,phase:c_int,x:f32,y:f32,button:c_int,screen_x:f32,screen_y:f32,dx:f32,dy:f32);
    pub fn gpui_pd_view_snapshot(id:u32)->*const std::ffi::c_char;
    pub fn gpui_pd_gop_snapshot()->*const c_char;
    pub fn gpui_pd_gop_values();
    pub fn pd_getdspstate()->c_int;
    pub fn gpui_pd_begin()->c_int;
    pub fn gpui_pd_end()->c_int;
    pub fn gpui_pd_register(id:u32,parent:u32,index:c_int)->c_int;
    pub fn gpui_pd_bridge(id:u32,flags:c_int)->c_int;
    pub fn gpui_pd_remove(id:u32)->c_int;
    pub fn gpui_pd_create(id:u32,parent:u32,fragment:*const c_char)->c_int;
    pub fn gpui_pd_wire(from:u32,outlet:c_int,to:u32,inlet:c_int,connect:c_int)->c_int;
    pub fn gpui_pd_array_size(id:u32)->c_int;
    pub fn gpui_pd_array_write(id:u32,data:*const f32,count:c_int)->c_int;
    pub fn gpui_pd_array_read(id:u32,output:*mut f32,count:c_int)->c_int;
    pub fn gpui_pd_canvas_message(id:u32,selector:*const c_char,arguments:*const c_char)->c_int;
    pub fn gpui_pd_move(id:u32,x:c_int,y:c_int)->c_int;
    pub fn libpd_finish_list(receiver: *const c_char) -> c_int;
    pub fn libpd_finish_message(receiver: *const c_char, selector: *const c_char) -> c_int;
}

#[cfg(feature="ext-cyclone")]
pub const CYCLONE_ABSTRACTIONS:&[(&str,&[u8])]=&[
    ("dsponoff~.pd",include_bytes!("../vendor/cyclone/documentation/extra_files/dsponoff~.pd")),
    ("buffer~.pd",include_bytes!("../vendor/cyclone/cyclone_objects/abstractions/buffer~.pd")),
];
