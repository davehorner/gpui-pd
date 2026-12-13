#include "z_libpd.h"
#include "g_canvas.h"
#include <emscripten.h>

extern void bob_tilde_setup(void);
extern void gpui_js_setup(void);
extern void gpui_pd_child_setup(void);
extern void lrshift_tilde_setup(void);
static void *patch;
extern void gpui_pd_editor_reset(void);
t_canvas *gpui_pd_root(void) { return (t_canvas *)patch; }
static float output[128];
EM_JS(void, browser_print, (const char *s), {
    if (Module.onPdPrint) Module.onPdPrint(UTF8ToString(s));
});
EM_JS(void, browser_float, (const char *s, float value), {
    if (Module.onPdFloat) Module.onPdFloat(UTF8ToString(s), value);
});
EM_JS(void, browser_bang, (const char *s), {
    if (Module.onPdBang) Module.onPdBang(UTF8ToString(s));
    else if (Module.onPdFloat) Module.onPdFloat(UTF8ToString(s), 1);
});
EM_JS(void, browser_symbol, (const char *s, const char *value), {
    if (Module.onPdSymbol) Module.onPdSymbol(UTF8ToString(s), UTF8ToString(value));
});
EM_JS(void, browser_sequence_start, (const char *s, const char *selector, int list), {
    Module.pdSequence={receiver:UTF8ToString(s),selector:UTF8ToString(selector),list,values:[]};
});
EM_JS(void, browser_sequence_atom, (int number, float value, const char *symbol), {
    Module.pdSequence.values.push(number?value:UTF8ToString(symbol));
});
EM_JS(void, browser_sequence_end, (), {
    const message=Module.pdSequence;Module.pdSequence=null;
    if(message.list){if(Module.onPdList)Module.onPdList(message.receiver,message.values);}
    else if(Module.onPdMessage)Module.onPdMessage(message.receiver,message.selector,message.values);
});
static void browser_sequence(const char *s,const char *selector,int list,int argc,t_atom *argv){
    browser_sequence_start(s,selector,list);
    for(int i=0;i<argc;i++)if(libpd_is_float(argv+i))browser_sequence_atom(1,libpd_get_float(argv+i),"");
        else browser_sequence_atom(0,0,libpd_is_symbol(argv+i)?libpd_get_symbol(argv+i):"<pointer>");
    browser_sequence_end();
}
static void browser_list(const char *s,int argc,t_atom *argv){browser_sequence(s,"list",1,argc,argv);}
static void browser_message(const char *s,const char *selector,int argc,t_atom *argv){browser_sequence(s,selector,0,argc,argv);}
int gpui_pd_init(int sample_rate) {
    libpd_set_printhook(browser_print);
    libpd_set_floathook(browser_float);
    libpd_set_banghook(browser_bang);
    libpd_set_symbolhook(browser_symbol);
    libpd_set_listhook(browser_list);
    libpd_set_messagehook(browser_message);
    libpd_init();
    gpui_js_setup();
    gpui_pd_child_setup();
    bob_tilde_setup();
    lrshift_tilde_setup();
#ifdef GPUI_EXT_ELSE_KEYBOARD
    extern void gpui_pd_keyboard_setup(void);
    gpui_pd_keyboard_setup();
#endif
    return libpd_init_audio(0, 2, sample_rate);
}
int gpui_pd_open_at(const char *directory) {
    gpui_pd_editor_reset();
    if (patch) libpd_closefile(patch);
    patch = libpd_openfile("main.pd", directory);
    if (!patch) return -1;
    libpd_start_message(1);
    libpd_add_float(1);
    libpd_finish_message("pd", "dsp");
    return libpd_blocksize();
}
int gpui_pd_open(void) { return gpui_pd_open_at("/patches"); }
static int music_level(t_canvas *canvas,float level){
    int count=0;
    for(t_gobj *object=canvas->gl_list;object;object=object->g_next)if(pd_class(&object->g_pd)==canvas_class){
        t_canvas *child=(t_canvas *)object;t_binbuf *text=child->gl_obj.te_binbuf;
        if(text&&binbuf_getnatom(text)>0&&atom_getsymbol(binbuf_getvec(text))==gensym("output~")){
            char receiver[80];snprintf(receiver,sizeof(receiver),"%d-hsl-set",libpd_getdollarzero(child));
            t_symbol *symbol=gensym(receiver);if(symbol->s_thing){pd_float(symbol->s_thing,level);count++;}
        }
        count+=music_level(child,level);
    }return count;
}
int gpui_pd_music_level(float level){return patch?music_level((t_canvas *)patch,level):-1;}
float *gpui_pd_render(void) {
    libpd_process_float(1, 0, output);
    return output;
}
int gpui_pd_dollarzero(void) { return patch ? libpd_getdollarzero(patch) : 0; }
