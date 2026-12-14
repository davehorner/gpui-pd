use std::{env, fs, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-env-changed=GPUI_PD_EXPORT_SOURCES");
    println!("cargo:rerun-if-changed=vendor/pure-data");
    let else_enabled=env::var_os("CARGO_FEATURE_EXT_ELSE").is_some();
    let else_root=PathBuf::from("vendor/else");
    let mut else_sources=Vec::new();
    if else_enabled {
        println!("cargo:rerun-if-changed=vendor/else");
        println!("cargo:rerun-if-changed=src/else");
        let manifest:serde_json::Value=serde_json::from_str(&fs::read_to_string(else_root.join("manifest.json")).unwrap()).unwrap();
        let mut assets=String::from("pub const ELSE_ABSTRACTIONS: &[(&str,&[u8])] = &[\n");
        for file in manifest["files"].as_array().unwrap(){
            let name=file["path"].as_str().unwrap();let path=else_root.join(name);
            if file["feature"].as_str()==Some("media-gstreamer")&&env::var_os("CARGO_FEATURE_MEDIA_GSTREAMER").is_none(){continue;}
            if name.ends_with(".c"){else_sources.push(path);}
            else if name.ends_with(".pd"){
                let filename=path.file_name().unwrap().to_str().unwrap();
                if filename=="histogram.pd" {
                    // Upstream 5ccb4d0 routes import to resize and size to import.
                    // Correct the runtime copy; retain the reviewed upstream asset.
                    let adapter=PathBuf::from(env::var_os("OUT_DIR").unwrap()).join(filename);
                    let source=fs::read_to_string(&path).unwrap()
                        .replace("#X connect 10 6 3 0;","#X connect 10 6 7 0;")
                        .replace("#X connect 10 7 7 0;","#X connect 10 7 3 0;");
                    fs::write(&adapter,source).unwrap();
                    assets.push_str(&format!("({filename:?},include_bytes!({:?})),\n",adapter.to_str().unwrap()));continue;
                }
                if filename=="list.inc.pd" {
                    // This legacy arithmetic abstraction expects addition; newer op defaults to comparison.
                    let adapter=PathBuf::from(env::var_os("OUT_DIR").unwrap()).join(filename);
                    fs::write(&adapter,fs::read_to_string(&path).unwrap().replace(" else/op;"," else/op +;")).unwrap();
                    assets.push_str(&format!("({filename:?},include_bytes!({:?})),\n",adapter.to_str().unwrap()));
                    continue;
                }
                if matches!(filename,"player~.pd"|"pvoc.player~.pd"|"gran.player~.pd"|"sample~.pd"|"pvoc~.pd"|"player.mc~.pd") {
                    let adapter=PathBuf::from(env::var_os("OUT_DIR").unwrap()).join(filename);
                    let mut source=fs::read_to_string(&path).unwrap().replace(" soundfiler;"," gpui/gst-soundfiler;").replace("else/format set %s-\\$1","gpui/pvoc-array-name \\$1");
                    if filename=="player.mc~.pd" {
                        // The pinned sample~ uses load and reports frames/rate/channels.
                        source=source.replace("168 246 open ","168 246 load ").replace("unpack f f f f;","unpack f f f;").replace("connect 17 3 12 0;","connect 17 2 12 0;");
                    }
                    fs::write(&adapter,source).unwrap();
                    assets.push_str(&format!("({filename:?},include_bytes!({:?})),\n",adapter.to_str().unwrap()));continue;
                }
                assets.push_str(&format!("({filename:?},include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"),\"/vendor/else/{name}\"))),\n"));
            }
        }
        for filename in ["play.file~.pd","fdn.rev~.pd","display.pd","range.hsl.pd"] {assets.push_str(&format!("({filename:?},include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"),\"/src/else/abstractions/{filename}\"))),\n"));}
        for file in fs::read_dir("vendor/pure-data/extra").unwrap(){let path=file.unwrap().path();if path.extension().is_some_and(|s|s=="pd"){
            let filename=path.file_name().unwrap().to_str().unwrap();assets.push_str(&format!("({filename:?},include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"),\"/vendor/pure-data/extra/{filename}\"))),\n"));
        }}
        assets.push_str("];\n");fs::write(PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("else_assets.rs"),assets).unwrap();
    }
    if env::var_os("CARGO_FEATURE_NATIVE").is_none() || env::var("CARGO_CFG_TARGET_FAMILY").as_deref() == Ok("wasm") { return; }
    let source = PathBuf::from("vendor/pure-data");
    let makefile = fs::read_to_string(source.join("libpd/Makefile")).unwrap().replace("\\\n", " ");
    let mut build = cc::Build::new();
    if env::var_os("CARGO_FEATURE_EXT_CYCLONE").is_some(){build_cyclone(&mut build);}
    if else_enabled {
        build.flag_if_supported("-Werror=implicit-function-declaration");
        if env::var("CARGO_CFG_TARGET_OS").as_deref()==Ok("windows"){build.flag("/we4013");}
        let generated=PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("else-source");fs::create_dir_all(&generated).unwrap();
        for source in else_sources {
            let target=generated.join(source.strip_prefix(&else_root).unwrap());fs::create_dir_all(target.parent().unwrap()).unwrap();
            let extra=match source.file_name().unwrap().to_str().unwrap(){
                "numbox~.c"=>"float gpui_else_numbox_value(void *object){t_numbox *x=object;return x->x_outmode?x->x_out_val:x->x_in_val;}",
                "knob.c"=>"float gpui_else_knob_value(void *object){return ((t_knob *)object)->x_fval;}",
                "keyboard.c"=>"int gpui_else_keyboard_read(void *object,float *out,int count){t_keyboard *x=object;if(count!=128)return -1;for(int i=0;i<128;i++)out[i]=x->x_tgl_notes[i]!=0;return 0;}",
                "button.c"=>"float gpui_else_button_value(void *object){return ((t_button *)object)->x_state;}",
                "popmenu.c"=>"float gpui_else_popmenu_value(void *object){return ((t_menu *)object)->x_idx;} int gpui_else_popmenu_count(void *object){return ((t_menu *)object)->x_n_items;} const char *gpui_else_popmenu_item(void *object,int index){return ((t_menu *)object)->x_items[index]->s_name;}",
                "scope~.c"=>"int gpui_else_scope_size(void *object){return ((t_scope *)object)->x_bufsize*2+1;} int gpui_else_scope_read(void *object,float *output,int count){t_scope *x=object;if(count!=x->x_bufsize*2+1)return -1;output[0]=x->x_xymode;for(int i=0;i<x->x_bufsize;i++){output[i*2+1]=x->x_xbuflast[i];output[i*2+2]=x->x_ybuflast[i];}return 0;}",
                _=>"",
            };
            // Expose pointer events without creating a Tcl/Tk mouse grab.
            // Keep upstream pad source immutable; adapt only the build copy.
            // The embedded renderer owns visibility; there is no Tcl/Tk window.
            let mut contents=fs::read_to_string(&source).unwrap();
            if source.file_name().is_some_and(|s|s=="f2s~.c"||s=="float2sig~.c") {
                // Newer multichannel abstractions send lists to the old mono API.
                contents=if source.file_name().is_some_and(|s|s=="f2s~.c"){String::from("#define GPUI_F2S_ALIAS\n")}else{String::new()};
                contents.push_str("#include \"float2sig.h\"\n");
            }
            if source.file_name().is_some_and(|s|s=="wt2d~.c") {
                // Correct rectangular grid stride and the two-argument n callback.
                contents=contents.replace("(x->x_rows)","(x->x_columns)")
                    .replace("x->x_rows = f1 < 1 ? 1 : (int)f2;","x->x_rows = f2 < 1 ? 1 : (int)f2;")
                    .replace("gensym(\"n\"), A_FLOAT, 0)","gensym(\"n\"), A_FLOAT, A_FLOAT, 0)")
                    .replace("while(ac && av->a_type == A_FLOAT){","while(ac && av->a_type == A_FLOAT && n < MAXLEN){");
            }
            if source.file_name().is_some_and(|s|s=="pad.c") {
                let pointer=r#"static void gpui_pad_pointer(t_pad *x,t_floatarg phase,t_floatarg px,t_floatarg py){
                    t_atom a[2];x->x_x=(int)px;x->x_y=(int)py;
                    if(phase==0 || phase==2){SETFLOAT(a,phase==0?1:0);outlet_anything(x->x_obj.ob_outlet,gensym("click"),1,a);}
                    if(phase!=2){SETFLOAT(a,x->x_x);SETFLOAT(a+1,x->x_y);outlet_list(x->x_obj.ob_outlet,&s_list,2,a);}
                }
                "#;
                let factory=r#"
                extern int pd_setloadingabstraction(t_symbol *);
                extern void canvas_restoreunclosed(t_canvas *,const char *);
                extern void canvas_popabstraction(t_canvas *);
                static void *gpui_pad_create(t_symbol *name,int argc,t_atom *argv){
                    if(!strcmp(name->s_name,"pad")){
                        char directory[MAXPDSTRING],*filename;
                        int fd=canvas_open(canvas_getcurrent(),"pad",".pd",directory,&filename,MAXPDSTRING,1);
                        if(fd>=0){
                            sys_close(fd);
                            if(pd_setloadingabstraction(name)){pd_error(0,"pad: can't load abstraction within itself");return 0;}
                            /* Mirror Pd's abstraction creator without registering
                               a process-global pseudo-class named pad. */
                            t_pd *was=s__X.s_thing;
                            canvas_setargs(argc,argv);
                            binbuf_evalfile(gensym(filename),gensym(directory));
                            canvas_restoreunclosed((t_canvas *)was,filename);
                            if(s__X.s_thing && was!=s__X.s_thing)canvas_popabstraction((t_canvas *)s__X.s_thing);
                            else s__X.s_thing=was;
                            canvas_setargs(0,0);
                            return pd_newest();
                        }
                    }
                    return pad_new(name,argc,argv);
                }
                "#;
                // Static registration must not steal a local pad.pd voice from
                // an unqualified [pad]/[clone pad]. Explicit else/pad stays GUI.
                contents=contents.replace("void pad_setup(void)",&format!("{pointer}{factory}void pad_setup(void)"))
                    .replace("class_new(gensym(\"pad\"), (t_newmethod)pad_new,", "class_new(gensym(\"pad\"), (t_newmethod)gpui_pad_create,")
                    .replace("class_addmethod(pad_class, (t_method)pad_dim", "class_addmethod(pad_class,(t_method)gpui_pad_pointer,gensym(\"_gpui_pointer\"),A_FLOAT,A_FLOAT,A_FLOAT,0);\n    class_addmethod(pad_class, (t_method)pad_dim");
            }
            if source.file_name().is_some_and(|s|s=="elsefile.c") {
                // Reserved bindings belong to the selected libpd instance.
                contents=contents.replace("static t_symbol *ps__C;", "")
                    .replace("ps__C = gensym(\"#C\");", "")
                    .replace("ps__C", "gensym(\"#C\")");
            }
            if source.file_name().is_some_and(|s|s=="note.out.c"||s=="touch.out.c"||s=="ptouch.out.c"||s=="bend.out.c"||s=="pgm.out.c"||s=="ctl.out.c") {
                // Embedded MIDI leaves through libpd's host byte hook, not Pd's OS backend.
                contents=format!("extern void outmidi_byte(int,int);\n{}",contents.replace("sys_putmidibyte(0, value);","outmidi_byte(0, value);"));
            }
            if source.file_name().is_some_and(|s|s=="packet~.c") {
                contents=format!("#define wrap_phase gpui_else_packet_wrap_phase\n{contents}");
            }
            if source.file_name().is_some_and(|s|s=="slew2~.c") {
                // A_DEFFLOAT constructors receive floats, not a leading symbol.
                contents=contents.replace("slew2_new(t_symbol *s, t_floatarg f1, t_floatarg f2)","slew2_new(t_floatarg f1, t_floatarg f2)")
                    .replace("    s = NULL;\n    t_slew2 *x", "    t_slew2 *x");
            }
            if source.file_name().is_some_and(|s|s=="car2pol.c") {
                // Keep the unused legacy setup symbol distinct from Cyclone's.
                contents=contents.replace("void cartopol_setup(","void gpui_else_legacy_cartopol_setup(");
            }
            if source.file_name().is_some_and(|s|s=="dir.c") {
                contents=contents.replace("if(pch-dirname->s_name == 1)","if(pch && pch-dirname->s_name == 1)")
                    .replace("*last_slash = '\\0';","if(!last_slash) last_slash=strrchr(x->x_directory, '\\\\'); if(last_slash) *last_slash = '\\0';")
                    .replace("sprintf(x->x_directory, \"%s/%s\", x->x_directory, dirname->s_name);","snprintf(x->x_directory, MAXPDSTRING, \"%s/%s\", tempdir, dirname->s_name);")
                    .replace("while((result = readdir(x->x_dir)))","while(x->x_n < MAXN && (result = readdir(x->x_dir)))")
                    .replace("const char *extension = &result->d_name[len-extlen];","if(len<extlen)continue; const char *extension = &result->d_name[len-extlen];");
            }
            if source.file_name().is_some_and(|s|s=="vu~.c") {
                // One aggregate meter: mean channel power and maximum channel peak.
                contents=contents.replace("int         x_block;","int         x_channels; int x_block;")
                    .replace("x->x_block = sp[0]->s_n;","x->x_channels = sp[0]->s_nchans; x->x_block = sp[0]->s_n;")
                    .replace("sizeof(t_sigvu), 0, A_DEFFLOAT","sizeof(t_sigvu), CLASS_MULTICHANNEL, A_DEFFLOAT");
                let begin=contents.find("sum += *hp++").unwrap();
                let end=begin+contents[begin..].find("p = *fp * -1;").unwrap()+"p = *fp * -1;".len();
                contents.replace_range(begin..end,"double power=0; for(int channel=0;channel<x->x_channels;channel++){float value=fp[channel*n];power+=(double)value*value;if(fabsf(value)>p)p=fabsf(value);} sum += *hp++ * (power/x->x_channels);");
            }
            if source.file_name().is_some_and(|s|s=="autofade2~.c") {
                // Older gran~ sends float gates to the main signal inlet.
                contents=contents.replace("t_object  x_obj;","t_object  x_obj; t_float x_scalar;").replace("class_addmethod(autofade2_class, nullfn, gensym(\"signal\"), 0);","CLASS_MAINSIGNALIN(autofade2_class, t_autofade2, x_scalar);");
            }
            if env::var("CARGO_CFG_TARGET_OS").as_deref()==Ok("windows"){contents=format!("#include <float.h>\n{contents}");}
            if source.file_name().unwrap()=="envgen~.c"&&env::var("CARGO_CFG_TARGET_OS").as_deref()==Ok("windows") {
                contents=format!("#include <malloc.h>\n{}",contents.replace("t_atom temp_at[ac-nlines];","t_atom *temp_at=_alloca(sizeof(t_atom)*(ac-nlines>0?ac-nlines:1));")
                    .replace("t_atom temp_at[z-nlines];","t_atom *temp_at=_alloca(sizeof(t_atom)*(z-nlines>0?z-nlines:1));"));
            }
            if source.file_name().unwrap()=="rand.f.c" {
                // Preserve fractional bounds when reversing the range.
                contents=contents.replace("int temp = min;","float temp = min;");
            }
            if source.file_name().unwrap()=="rand.f~.c" {
                // The pinned source truncates fractional bounds through int helpers.
                contents=contents.replace("atom_getintarg(0, ac, av)","atom_getfloatarg(0, ac, av)")
                    .replace("int temp = out_low;","float temp = out_low;");
            }
            if source.file_name().unwrap()=="scope~.c" {
                contents=contents.replace("if(!glist_isvisible(x->x_glist) || !gobj_shouldvis((t_gobj *)x, x->x_glist))", "if(0)");
            }
            fs::write(&target,format!("#include \"api.h\"\n{}\n{}\n",contents,extra)).unwrap();build.file(target);
        }
        for file in manifest_headers(&else_root){let destination=generated.join(file.strip_prefix(&else_root).unwrap());fs::create_dir_all(destination.parent().unwrap()).unwrap();fs::copy(file,destination).unwrap();}
        build.include(else_root.join("Source/Shared")).define("GPUI_EXT_ELSE",None);
        build.file(source.join("extra/sigmund~/sigmund~.c"));
        build.file(else_root.join("setup.c")).file("src/else/display.c").file("src/else/range.c").file("src/else/compat.c").file("src/else/canvas.c").file("src/else/slider2d.c").include("src/else");
        if env::var("CARGO_CFG_TARGET_OS").as_deref()==Ok("windows"){build.include("compat/else");}
    }
    if else_enabled || env::var_os("CARGO_FEATURE_MEDIA_GSTREAMER").is_some(){
        build.file("src/gstreamer_media.c");
        if env::var_os("CARGO_FEATURE_MEDIA_GSTREAMER").is_some(){build.define("GPUI_MEDIA_GSTREAMER",None);}
        println!("cargo:rerun-if-changed=src/gstreamer_media.c");
    }
    println!("cargo:rerun-if-changed=src/soundfile_decode.h");
    println!("cargo:rerun-if-changed=src/pd_editor.c");
    println!("cargo:rerun-if-changed=src/pd_native_helpers.c");
    build.file("src/pd_native_helpers.c");
    build.file("src/pd_child.c");
    println!("cargo:rerun-if-changed=src/pd_child.c");
    let stdout=fs::read_to_string(source.join("extra/stdout/stdout.c")).unwrap().replace("\r\n","\n");
    let stdout=stdout.replace("static void stdout_anything(t_stdout *x, t_symbol *s, int argc, t_atom *argv)\n{", "extern int gpui_pd_child_stdout(t_symbol *,int,t_atom *);\nstatic void stdout_anything(t_stdout *x, t_symbol *s, int argc, t_atom *argv)\n{\n    if(gpui_pd_child_stdout(s,argc,argv))return;");
    let adapter=PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("stdout-child.c");
    fs::write(&adapter,stdout).unwrap();build.file(adapter).include(source.join("extra/stdout"));

    build.file(source.join("extra/bob~/bob~.c"));
    build.file(source.join("extra/lrshift~/lrshift~.c"));
    build.file("src/pd_editor.c").define("GPUI_PD_NATIVE",None);
    build.include(source.join("src")).define("PD", None).define("PD_INTERNAL", None)
        .define("PDINSTANCE", None).define("PDTHREADS", Some(if env::var("CARGO_CFG_TARGET_OS").as_deref()==Ok("windows"){"0"}else{"1"})).define("USEAPI_DUMMY", None).define("LIBPD_NO_NUMERIC", None)
        .define("EXTERN", Some("extern")).warnings(false).opt_level(2);
    for variable in ["PDSRC", "LIBPDSRC"] {
        let prefix = format!("{variable} = ");
        let line = makefile.lines().find_map(|line| line.strip_prefix(&prefix)).unwrap();
        for file in line.split_whitespace() {
            if file=="s_loader.c" {
                // Upstream's global loaded-module list stores instance-owned
                // symbols. Freed/reused symbols cause false cache hits and a
                // recursive new_anything loop under PDINSTANCE. Own the names.
                let original=fs::read_to_string(source.join("src").join(file)).unwrap();
                assert!(original.contains("t_symbol *ll_name;")&&original.contains("if (ll->ll_name == s)"));
                let adapted=original.replace("t_symbol *ll_name;","char *ll_name;")
                    .replace("    t_symbol *s = gensym(classname);","")
                    .replace("if (ll->ll_name == s)","if (!strcmp(ll->ll_name, classname))")
                    .replace("ll->ll_name = gensym(classname);","ll->ll_name = (char *)getbytes(strlen(classname)+1);\n    if (!ll->ll_name) { freebytes(ll, sizeof(*ll)); return; }\n    strcpy(ll->ll_name, classname);");
                let generated=PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("loader-cache.c");
                fs::write(&generated,adapted).unwrap();build.file(generated);
            }else if file=="d_soundfile.c"{
                let original=fs::read_to_string(source.join("src").join(file)).unwrap();
                let adapted=if env::var_os("CARGO_FEATURE_MEDIA_GSTREAMER").is_some(){original.replace("sf_fd = open_soundfile_via_fd(fd, sf, skipframes);","sf_fd = open_soundfile_via_fd(fd, sf, skipframes);\n    if(sf_fd<0 && errno==SOUNDFILE_ERRUNKNOWN) sf_fd=gpui_media_open_soundfile(buf,dummy,sf,skipframes);")}else{original};
                let declaration="#include \"d_soundfile.h\"\nextern int gpui_media_open_soundfile(const char*,const char*,t_soundfile*,size_t);\n";
                let generated=PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("soundfile-gstreamer.c");
                fs::write(&generated,format!("{declaration}{adapted}\n{}",fs::read_to_string("src/soundfile_decode.h").unwrap())).unwrap();build.file(generated);
            }else{build.file(source.join("src").join(file));}
        }
    }
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        build.include("compat");
        build.define("WIN32", None).define("_WIN32", None).define("_CRT_SECURE_NO_WARNINGS", None)
            .flag_if_supported("/std:c11").flag_if_supported("/experimental:c11atomics");
        println!("cargo:rustc-link-lib=ws2_32");
        println!("cargo:rustc-link-lib=winmm");
    } else {
        build.define("HAVE_UNISTD_H", None).define("HAVE_ALLOCA_H", None);
        let target_os=env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
        if matches!(target_os.as_str(),"macos"|"ios") {
            build.define("HAVE_MACHINE_ENDIAN_H",None);
        }
        if matches!(target_os.as_str(),"linux"|"android") {
            build.define("HAVE_ENDIAN_H", None);
            println!("cargo:rustc-link-lib=m");
            println!("cargo:rustc-link-lib=dl");
            if target_os=="linux" {println!("cargo:rustc-link-lib=pthread");}
        }
        if target_os=="android" {
            // glob entered Bionic in API 28. Resolve it at runtime so the host
            // can retain API 26 support; older devices report a file-glob error.
            build.include("compat/android").file("compat/android/glob.c");
        }
    }
    if let Some(path)=env::var_os("GPUI_PD_EXPORT_SOURCES"){
        export_sources(&build,std::path::Path::new(&path),false);
    }else{build.compile("pd_engine");}
    if else_enabled {
        let root=PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("plaits-source");
        fs::create_dir_all(&root).unwrap();
        let manifest:serde_json::Value=serde_json::from_str(&fs::read_to_string(else_root.join("manifest.json")).unwrap()).unwrap();
        for file in manifest["files"].as_array().unwrap(){let name=file["path"].as_str().unwrap();if let Some(relative)=name.strip_prefix("Source/Audio/plaits~/"){
            let target=root.join(relative);fs::create_dir_all(target.parent().unwrap()).unwrap();
            let mut text=fs::read_to_string(else_root.join(name)).unwrap();
            if relative=="plaits/dsp/fm/algorithms.h"&&env::var("CARGO_CFG_TARGET_ENV").as_deref()==Ok("msvc"){
                // MSVC treats the four uninitialized specialization declarations
                // as const definitions (C2737). The class declares these members;
                // their actual initialized specializations remain in algorithms.cc.
                text=text.lines().filter(|line|!line.starts_with("template<> const ")).collect::<Vec<_>>().join("\n");
            }
            fs::write(target,text).unwrap();
        }}
        let mut cpp=cc::Build::new();cpp.cpp(true).std("c++17").warnings(false).opt_level(2)
            .include(&root).include(source.join("src")).define("TEST","1").define("_USE_MATH_DEFINES",None)
            .define("PD",None).define("PD_INTERNAL",None).define("PDINSTANCE",None).define("EXTERN","extern")
            .define("PDTHREADS",if env::var("CARGO_CFG_TARGET_OS").as_deref()==Ok("windows"){"0"}else{"1"});
        for file in manifest["files"].as_array().unwrap(){let name=file["path"].as_str().unwrap();if name.ends_with(".cc")||name.ends_with(".cpp"){cpp.file(root.join(name.strip_prefix("Source/Audio/plaits~/").unwrap()));}}
        if let Some(path)=env::var_os("GPUI_PD_EXPORT_SOURCES"){
            export_sources(&cpp,std::path::Path::new(&path),true);
        }else{cpp.compile("gpui_else_plaits");}
    }
}

// The browser build uses these same reviewed/adapted extension sources, rather
// than maintaining a second list that silently omits native object classes.
fn export_sources(build:&cc::Build,path:&std::path::Path,cpp:bool){
    let root=env::current_dir().unwrap();
    let record=serde_json::json!({"files":build.get_files().map(|p|root.join(p)).collect::<Vec<_>>(),"generated":env::var_os("OUT_DIR").map(PathBuf::from)});
    let mut manifest:serde_json::Value=if cpp{serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()}else{serde_json::json!({})};
    manifest[if cpp{"cpp"}else{"c"}]=record;
    fs::write(path,serde_json::to_vec_pretty(&manifest).unwrap()).unwrap();
}

fn manifest_headers(root:&std::path::Path)->Vec<PathBuf>{let manifest:serde_json::Value=serde_json::from_str(&fs::read_to_string(root.join("manifest.json")).unwrap()).unwrap();manifest["files"].as_array().unwrap().iter().filter_map(|f|f["path"].as_str().filter(|p|p.ends_with(".h")).map(|p|root.join(p))).collect()}

fn build_cyclone(build:&mut cc::Build) {
    let root=PathBuf::from("vendor/cyclone");
    println!("cargo:rerun-if-changed=vendor/cyclone");
    let manifest:serde_json::Value=serde_json::from_str(&fs::read_to_string(root.join("manifest.json")).unwrap()).unwrap();
    let generated=PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("cyclone-source");
    fs::create_dir_all(&generated).unwrap();
    let mut declarations=String::from("/* Generated Cyclone registration; original sources remain unchanged. */\n");
    let mut calls=String::new();
    for file in manifest["files"].as_array().unwrap(){
        let name=file["path"].as_str().unwrap();if !name.ends_with(".c"){continue;}
        let mut text=fs::read_to_string(root.join(name)).unwrap().replace("#include \"magicbit.h\"", "#include \"common/magicbit.h\"").replace("#include \"grow.h\"", "#include \"common/grow.h\"");
        text=text.replace("#include \"cybuf.h\"", "#include \"signal/cybuf.h\"").replace("#include \"shared.h\"", "#include \"common/shared.h\"");
        if name=="cyclone_objects/binaries/audio/rand.c" {
            text=text.replace("#include <common/random.h>","#include \"gpui_cyclone_random.h\"");
        }
        if name=="cyclone_objects/binaries/audio/peek.c" {
            // Validation may resolve or replace the named array's storage.
            text=text.replace("t_word *vp = c->c_vectors[0];","t_word *vp;")
                .replace("cybuf_validate(c, 1);","cybuf_validate(c, 1); vp=c->c_vectors[0];");
        }
        if name=="cyclone_objects/binaries/audio/gate.c" {
            text=text.replace("CYCLONE_OBJ_API void gate_tilde_setup(void)","static void gpui_gate_free(t_gate *x){freebytes(x->x_ovecs,x->x_sig_outs*sizeof(*x->x_ovecs));}\nCYCLONE_OBJ_API void gate_tilde_setup(void)")
                .replace("(t_newmethod)gate_new, 0,","(t_newmethod)gate_new, (t_method)gpui_gate_free,")
                .replace("x->x_sig_outs = (int)sig_outs;","sig_outs = (int)sig_outs; x->x_sig_outs = (int)sig_outs;");
        }
        if name=="cyclone_objects/binaries/audio/selector.c" {
            text=text.replace("x->x_sigputs * sizeof(x->x_hasfeeders)","x->x_sigputs * sizeof(*x->x_hasfeeders)");
        }
        let kind=if name.contains("/audio/"){"audio"}else{"control"};
        for setup in file["setups"].as_array().into_iter().flatten(){
            let setup=setup.as_str().unwrap();let renamed=format!("gpui_cyclone_{kind}_{setup}");
            text=text.replace(setup,&renamed);
            // Only the primary registration is needed, not legacy capitalized aliases.
            if setup==file["setups"][0].as_str().unwrap(){declarations.push_str(&format!("extern void {renamed}(void);\n"));calls.push_str(&format!("{renamed}();\n"));}
        }
        for name in file["names"].as_array().into_iter().flatten(){let name=name.as_str().unwrap();if !name.starts_with("cyclone/")&&!file["bare_names"].as_array().is_some_and(|names|names.iter().any(|n|n.as_str()==Some(name))){text=text.replace(&format!("gensym(\"{name}\")"),&format!("gensym(\"cyclone/{name}\")"));}}
        // accum's unchanged help uses both explicit and bare names. It has no
        // vanilla counterpart; retain the bare class and add the explicit alias.
        if name=="cyclone_objects/binaries/control/accum.c" {
            text=text.replace("class_addbang(accum_class, accum_bang);", "class_addcreator((t_newmethod)accum_new, gensym(\"cyclone/accum\"), A_DEFFLOAT, 0);\n    class_addbang(accum_class, accum_bang);");
        }
        if name=="cyclone_objects/binaries/control/counter.c" {
            text=text.replace("class_addbang(counter_class, counter_bang);", "class_addcreator((t_newmethod)counter_new, gensym(\"counter\"), A_GIMME, 0);\n    class_addbang(counter_class, counter_bang);");
        }
        let destination=generated.join(format!("{kind}-{}",std::path::Path::new(name).file_name().unwrap().to_str().unwrap()));
        // The host has no Tcl plugin loader. Keep DSP and metadata behavior.
        text=text.replace("pd_typedmess(&glob_pdobject, gensym(\"plugin-load\"), 2, av);", "/* Tcl browser plugin belongs to the standalone Pd GUI. */");
        text=text.replace("- NOTE: Loading this binary did install an object browser", "- Embedded host: Tcl object-browser plugin is not loaded");
        let mut prefix=String::new();
        for symbol in ["tanh_new","magic_setnan","magic_isnan","magic_isinf","magic_outlet_connections","magic_outlet_nextconnection","magic_inlet_connection","bitwise_getbitmask","grow_nodata","grow_withdata","grow_withtail"]{prefix.push_str(&format!("#define {symbol} gpui_cyclone_{symbol}\n"));}
        fs::write(&destination,format!("{prefix}{text}")).unwrap();build.file(destination);
    }
    declarations.push_str("extern void gpui_cyclone_compat_setup(void);\n");
    calls.push_str("gpui_cyclone_compat_setup();\n");
    build.file("src/cyclone/compat.c");
    println!("cargo:rerun-if-changed=src/cyclone");
    declarations.push_str(&format!("void gpui_cyclone_setup(void){{\n{calls}}}\n"));
    let setup=generated.join("setup.c");fs::write(&setup,declarations).unwrap();build.file(setup);
    build.include("src/cyclone").include(root.join("shared")).define("CYCLONE_SINGLE_LIBRARY",Some("0")).define("GPUI_EXT_CYCLONE",None);
}
