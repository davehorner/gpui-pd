/* Small compatibility layer for the pinned upstream canvas internals.
   All calls run on the AudioWorklet thread, never concurrently with DSP. */
#include "m_pd.h"
#include "g_canvas.h"
#include "g_all_guis.h"
#include "m_imp.h"
#include <stdlib.h>
#include <string.h>
#include <stdio.h>

extern t_canvas *gpui_pd_root(void);
#ifdef GPUI_EXT_ELSE
extern float gpui_else_numbox_value(void *),gpui_else_knob_value(void *),gpui_else_button_value(void *),gpui_else_popmenu_value(void *);
extern int gpui_else_slider2d_read(void *,float *,int);
extern int gpui_else_scope_size(void *),gpui_else_scope_read(void *,float *,int),gpui_else_popmenu_count(void *);
extern const char *gpui_else_popmenu_item(void *,int);
#endif
#if defined(GPUI_EXT_ELSE) || defined(GPUI_EXT_ELSE_KEYBOARD)
extern int gpui_else_keyboard_read(void *,float *,int);
#endif
typedef struct {
    t_gobj *object;
    t_canvas *owner;
    t_gobj *feedback;
    t_gobj *peak_feedback;
    t_gobj *receive_feedback;
    t_symbol *input_alias;
    int flags;
} t_slot;
#ifdef GPUI_PD_NATIVE
typedef struct {t_slot *entries,*gop_entries;unsigned count,gop_count,next_runtime;int editing,previous_dsp;t_canvas *root;} t_editor_context;
static t_editor_context *context;
#define slots (context->entries)
#define capacity (context->count)
#define gop_slots (context->gop_entries)
#define gop_capacity (context->gop_count)
#define next_runtime (context->next_runtime)
#define transaction (context->editing)
#define dsp_before (context->previous_dsp)
t_canvas *gpui_pd_root(void){return context->root;}
void *gpui_pd_context_new(void){return calloc(1,sizeof(t_editor_context));}
void gpui_pd_context_select(void *value,void *root){context=value;context->root=root;}
void gpui_pd_context_free(void *value){t_editor_context *p=value;free(p->entries);free(p->gop_entries);free(p);if(context==p)context=0;}
#else
static t_slot *slots;
static unsigned capacity;
static t_slot *gop_slots;
static unsigned gop_capacity;
static unsigned next_runtime;
static int transaction, dsp_before;
#endif

void gpui_pd_gop_reset(void);
static void prune_runtime(void);
static t_slot *slot(unsigned id) { if(id&0x80000000u){unsigned i=id&0x7fffffffu;return i<gop_capacity&&gop_slots[i].object?gop_slots+i:0;} return id && id < capacity && slots[id].object ? slots+id : 0; }
static t_slot *reserve(unsigned id) {
    if(id&0x80000000u){
        unsigned i=id&0x7fffffffu;if(!i||i>4096)return 0;
        if(i>=gop_capacity){unsigned n=gop_capacity?gop_capacity:32;while(n<=i)n*=2;
            t_slot *p=realloc(gop_slots,n*sizeof(*p));if(!p)return 0;
            memset(p+gop_capacity,0,(n-gop_capacity)*sizeof(*p));gop_slots=p;gop_capacity=n;}
        return gop_slots+i;
    }
    if (!id || id > 1000000) return 0;
    if (id >= capacity) {
        unsigned next = capacity ? capacity : 128;
        while (next <= id) next *= 2;
        t_slot *memory = (t_slot *)realloc(slots, next * sizeof(*slots));
        if (!memory) return 0;
        memset(memory+capacity, 0, (next-capacity)*sizeof(*slots)); slots=memory; capacity=next;
    }
    return slots+id;
}
static t_canvas *owner(unsigned id) {
    if (!id) return gpui_pd_root();
    t_slot *s=slot(id);
    return s && pd_class(&s->object->g_pd)==canvas_class ? (t_canvas *)s->object : 0;
}
void gpui_pd_canvas_focus(unsigned id,int active) {
#ifdef GPUI_EXT_ELSE
    extern void gpui_else_canvas_focus(t_canvas*,int);
    gpui_else_canvas_focus(owner(id),active);
#endif
#ifdef GPUI_EXT_CYCLONE
    extern void gpui_cyclone_active_focus(void *,int);
    gpui_cyclone_active_focus(owner(id),active);
#else
    (void)id;(void)active;
#endif
}
void gpui_pd_canvas_state(unsigned id,int active,int visible,int editing,float x,float y,float width,float height){
#ifdef GPUI_EXT_ELSE
    extern void gpui_else_canvas_state(t_canvas*,int,int,int,float,float,float,float);
    gpui_else_canvas_state(owner(id),active,visible,editing,x,y,width,height);
#endif
    gpui_pd_canvas_focus(id,active);
}
void gpui_pd_canvas_mouse(unsigned id,int phase,float x,float y,int button,float screen_x,float screen_y,float dx,float dy){
#ifdef GPUI_EXT_ELSE
    extern void gpui_else_canvas_mouse(t_canvas*,int,float,float,int,float,float,float,float);
    gpui_else_canvas_mouse(owner(id),phase,x,y,button,screen_x,screen_y,dx,dy);
#endif
}
void gpui_pd_editor_reset(void) {
    gpui_pd_gop_reset();
    for (unsigned i=1;i<capacity;i++) if (slots[i].object && slots[i].input_alias)
        pd_unbind(&slots[i].object->g_pd, slots[i].input_alias);
    if (slots) memset(slots,0,capacity*sizeof(*slots));
    transaction=0;
}
int gpui_pd_begin(void) { if (transaction) return -1; dsp_before=canvas_suspend_dsp(); transaction=1; return 0; }
int gpui_pd_end(void) { if (!transaction) return -1; transaction=0; canvas_resume_dsp(dsp_before); return 0; }
int gpui_pd_register(unsigned id,unsigned parent,int index) {
    t_canvas *canvas=owner(parent); t_slot *s=reserve(id);
    if (!canvas || !s || s->object || index<0) return -1;
    t_gobj *object=canvas->gl_list;
    while (object && index--) object=object->g_next;
    if (!object) return -2;
    s->object=object;s->owner=canvas;return 0;
}
int gpui_pd_create(unsigned id,unsigned parent,const char *fragment) {
    t_canvas *canvas=owner(parent); t_slot *s=reserve(id);
    if (!canvas || !s || s->object) return -1;
    t_gobj *tail=canvas->gl_list;while(tail&&tail->g_next)tail=tail->g_next;
    t_binbuf *b=binbuf_new();binbuf_text(b,fragment,strlen(fragment));
    t_pd *boundn=s__N.s_thing,*bounda=gensym("#A")->s_thing,*boundc=gensym("#C")->s_thing;
    s__N.s_thing=&pd_canvasmaker;gensym("#A")->s_thing=0;gensym("#C")->s_thing=0;
    canvas_setcurrent(canvas);binbuf_eval(b,0,0,0);canvas_unsetcurrent(canvas);binbuf_free(b);
    s__N.s_thing=boundn;gensym("#A")->s_thing=bounda;gensym("#C")->s_thing=boundc;
    t_gobj *created=tail?tail->g_next:canvas->gl_list;
    if (!created || created->g_next) return -2;
    s->object=created;s->owner=canvas;return 0;
}
int gpui_pd_bridge(unsigned id,int flags) {
    t_slot *s=slot(id);if(!s)return -1;if(s->flags)return 0;s->flags=flags;
    char name[80];
    if(flags&11) {
        snprintf(name,sizeof(name),(flags&2)?"__gpui_array_%u":"__gpui_in_%u",id);
        s->input_alias=gensym(name);pd_bind(&s->object->g_pd,s->input_alias);
    }
    if(flags&13) {
        snprintf(name,sizeof(name),"__gpui_out_%u",id);
        t_atom args[4];SETFLOAT(args,0);SETFLOAT(args+1,0);SETSYMBOL(args+2,gensym("s"));SETSYMBOL(args+3,gensym(name));
        t_gobj *tail=s->owner->gl_list;while(tail&&tail->g_next)tail=tail->g_next;
        pd_typedmess(&s->owner->gl_pd,gensym("obj"),4,args);
        s->feedback=tail?tail->g_next:s->owner->gl_list;
        t_object *object=pd_checkobject(&s->object->g_pd),*sink=s->feedback?pd_checkobject(&s->feedback->g_pd):0;
        if(!sink)return -2;
        /* VU outlets report the meter's actual RMS and peak values. Tapping
           its inputs loses receive-symbol updates and the second inlet. */
        if(!(flags&8)&&(flags&5)&&object&&obj_noutlets(object)>0) obj_connect(object,0,sink,0);
        else if(object&&!strcmp(class_getname(pd_class(&s->object->g_pd)),"gatom")){
            t_binbuf *saved=binbuf_new();gobj_save(s->object,saved);
            if(binbuf_getnatom(saved)>10){
                t_symbol *send=atom_getsymbol(binbuf_getvec(saved)+10);
                if(send&&strcmp(send->s_name,"-")&&send->s_name[0]){
                    t_atom receive[4];SETFLOAT(receive,0);SETFLOAT(receive+1,0);SETSYMBOL(receive+2,gensym("r"));SETSYMBOL(receive+3,canvas_realizedollar(s->owner,send));
                    tail=s->owner->gl_list;while(tail&&tail->g_next)tail=tail->g_next;
                    pd_typedmess(&s->owner->gl_pd,gensym("obj"),4,receive);
                    s->receive_feedback=tail?tail->g_next:s->owner->gl_list;
                    t_object *receiver=s->receive_feedback?pd_checkobject(&s->receive_feedback->g_pd):0;
                    if(receiver)obj_connect(receiver,0,sink,0);
                }
            }
            binbuf_free(saved);
        }

        if((flags&4)&&object&&obj_noutlets(object)>1) {
            snprintf(name,sizeof(name),"__gpui_out_%u_peak",id);
            SETSYMBOL(args+3,gensym(name));
            tail=s->owner->gl_list;while(tail&&tail->g_next)tail=tail->g_next;
            pd_typedmess(&s->owner->gl_pd,gensym("obj"),4,args);
            s->peak_feedback=tail?tail->g_next:s->owner->gl_list;
            t_object *peak_sink=s->peak_feedback?pd_checkobject(&s->peak_feedback->g_pd):0;
            if(!peak_sink)return -2;
            obj_connect(object,1,peak_sink,0);
        }
    }
    return 0;
}
static int inside(t_canvas *canvas,t_canvas *ancestor) {
    for(;canvas;canvas=canvas->gl_owner)if(canvas==ancestor)return 1;return 0;
}
int gpui_pd_remove(unsigned id) {
    t_slot *s=slot(id);if(!s)return -1;
    t_gobj *object=s->object,*feedback=s->feedback,*peak_feedback=s->peak_feedback,*receive_feedback=s->receive_feedback;t_canvas *canvas=s->owner;
    t_canvas *child=pd_class(&object->g_pd)==canvas_class?(t_canvas *)object:0;
    for(unsigned i=1;i<capacity;i++)if(slots[i].object && (i==id || (child&&inside(slots[i].owner,child)))) {
        if(slots[i].input_alias)pd_unbind(&slots[i].object->g_pd,slots[i].input_alias);
        memset(slots+i,0,sizeof(*slots));
    }
    for(unsigned i=1;i<gop_capacity;i++)if(gop_slots[i].object && (gop_slots[i].object==object || (child&&inside(gop_slots[i].owner,child)))) {
        if(gop_slots[i].input_alias)pd_unbind(&gop_slots[i].object->g_pd,gop_slots[i].input_alias);
        memset(gop_slots+i,0,sizeof(*gop_slots));
    }
    if(feedback)glist_delete(canvas,feedback);
    if(peak_feedback)glist_delete(canvas,peak_feedback);
    if(receive_feedback)glist_delete(canvas,receive_feedback);
    glist_delete(canvas,object);return 0;
}
int gpui_pd_wire(unsigned source,int outlet,unsigned destination,int inlet,int connect) {
    t_slot *a=slot(source),*b=slot(destination);
    if(!a||!b||a->owner!=b->owner||outlet<0||inlet<0)return -1;
    t_object *from=pd_checkobject(&a->object->g_pd),*to=pd_checkobject(&b->object->g_pd);
    if(!from||!to||outlet>=obj_noutlets(from)||inlet>=obj_ninlets(to)) {
        /* A failed object remains a text box in Pd. Its saved wires have no
           corresponding runtime ports. Keep the document editable so the user
           can correct that object rather than aborting every future sync. */
        if(connect)pd_error(a->object,"editor: connection %u:%d -> %u:%d has no matching port",source,outlet,destination,inlet);
        return connect ? 1 : 0;
    }
    if(connect) {
        if(!canvas_isconnected(a->owner,from,outlet,to,inlet)&&!obj_connect(from,outlet,to,inlet))return -3;
    }else{
        obj_disconnect(from,outlet,to,inlet);
    }
    return 0;
}
int gpui_pd_move(unsigned id,int x,int y) {
    t_slot *s=slot(id);if(!s)return -1;
    if(pd_class(&s->object->g_pd)==garray_class)return 0;
    t_text *text=(t_text *)s->object;
    gobj_displace(s->object,s->owner,x-text->te_xpix,y-text->te_ypix);return 0;
}
int gpui_pd_rename_canvas(unsigned id,const char *name) {
    t_canvas *canvas=owner(id);if(!canvas)return -1;canvas_rename(canvas,gensym(name),0);return 0;
}
int gpui_pd_canvas_message(unsigned id,const char *selector,const char *arguments) {
    t_canvas *canvas=owner(id);if(!canvas)return -1;
    t_binbuf *b=binbuf_new();binbuf_text(b,arguments,strlen(arguments));
    pd_typedmess(&canvas->gl_pd,gensym(selector),binbuf_getnatom(b),binbuf_getvec(b));binbuf_free(b);return 0;
}
int gpui_pd_array_size(unsigned id) {
    t_slot *s=slot(id);int n;t_word *data;
#ifdef GPUI_EXT_ELSE
    if(s&&!strcmp(class_getname(pd_class(&s->object->g_pd)),"circle"))return 9;
    if(s&&!strcmp(class_getname(pd_class(&s->object->g_pd)),"slider2d"))return 6;
    if(s&&!strcmp(class_getname(pd_class(&s->object->g_pd)),"scope~"))return gpui_else_scope_size(s->object);
#endif
#if defined(GPUI_EXT_ELSE) || defined(GPUI_EXT_ELSE_KEYBOARD)
    if(s&&!strcmp(class_getname(pd_class(&s->object->g_pd)),"keyboard"))return 128;
#endif
    return s&&pd_class(&s->object->g_pd)==garray_class&&garray_getfloatwords((t_garray *)s->object,&n,&data)?n:-1;
}
int gpui_pd_array_read(unsigned id,float *output,int count) {
    t_slot *s=slot(id);int n;t_word *data;
#ifdef GPUI_EXT_ELSE
    if(s&&(!strcmp(class_getname(pd_class(&s->object->g_pd)),"slider2d")||!strcmp(class_getname(pd_class(&s->object->g_pd)),"circle")))return gpui_else_slider2d_read(s->object,output,count);
    if(s&&!strcmp(class_getname(pd_class(&s->object->g_pd)),"scope~"))return gpui_else_scope_read(s->object,output,count);
#endif
#if defined(GPUI_EXT_ELSE) || defined(GPUI_EXT_ELSE_KEYBOARD)
    if(s&&!strcmp(class_getname(pd_class(&s->object->g_pd)),"keyboard"))return gpui_else_keyboard_read(s->object,output,count);
#endif
    if(!s||pd_class(&s->object->g_pd)!=garray_class||!garray_getfloatwords((t_garray *)s->object,&n,&data)||count>n)return -1;
    for(int i=0;i<count;i++)output[i]=data[i].w_float;return 0;
}
int gpui_pd_array_write(unsigned id,const float *input,int count) {
    t_slot *s=slot(id);int n;t_word *data;
    if(!s||pd_class(&s->object->g_pd)!=garray_class||!garray_getfloatwords((t_garray *)s->object,&n,&data)||count>n)return -1;
    for(int i=0;i<count;i++)data[i].w_float=input[i];garray_redraw((t_garray *)s->object);return 0;
}
int gpui_pd_array_config(unsigned id,const char *name,int size,int flags) {
    t_slot *s=slot(id);if(!s||pd_class(&s->object->g_pd)!=garray_class||size<1||size>1000000)return -1;
    t_atom args[4];SETSYMBOL(args,gensym(name));SETFLOAT(args+1,size);SETFLOAT(args+2,flags);SETFLOAT(args+3,0);
    canvas_setcurrent(s->owner);pd_typedmess(&s->object->g_pd,gensym("arraydialog"),4,args);canvas_unsetcurrent(s->owner);return 0;
}
/* Used by tests to prove unchanged object identity and scheduler state survive edits. */
unsigned gpui_pd_object_address(unsigned id){t_slot *s=slot(id);return s?(unsigned)(uintptr_t)s->object:0;}

/* GOP aliases refer to the real instantiated abstraction objects. They never
   become saved document objects or change abstraction arguments / $0 identity. */
void gpui_pd_gop_reset(void) {
    prune_runtime();
    next_runtime=0;
    for(unsigned i=1;i<gop_capacity;i++)if(gop_slots[i].object){
        t_slot s=gop_slots[i];memset(gop_slots+i,0,sizeof(s));
        if(s.input_alias)pd_unbind(&s.object->g_pd,s.input_alias);
        if(s.feedback)glist_delete(s.owner,s.feedback);
        if(s.peak_feedback)glist_delete(s.owner,s.peak_feedback);
        if(s.receive_feedback)glist_delete(s.owner,s.receive_feedback);
    }
}
typedef struct {char *data;size_t len,cap;int failed;} t_gop_json;
static void gop_append(t_gop_json *b,const char *p,size_t n){
    if(b->failed||b->len+n>8*1024*1024){b->failed=1;return;}
    if(b->len+n+1>b->cap){size_t cap=(b->len+n+1)*2;char *next=realloc(b->data,cap);if(!next){b->failed=1;return;}b->data=next;b->cap=cap;}
    memcpy(b->data+b->len,p,n);b->len+=n;b->data[b->len]=0;
}
static void gop_text(t_gop_json *b,const char *p){gop_append(b,p,strlen(p));}
static void gop_quote(t_gop_json *b,const char *p,int n){
    gop_text(b,"\"");for(int i=0;i<n;i++){unsigned char c=p[i];
        if(c=='"'||c=='\\'){char escaped[2]={'\\',c};gop_append(b,escaped,2);}
        else if(c<32){char escaped[7];snprintf(escaped,sizeof(escaped),"\\u%04x",c);gop_text(b,escaped);}
        else if(c>=128){
            /* Pd permits Latin-1 symbol bytes (graph~ uses NBSP in its array
               name). Emit valid JSON without consuming adjacent escapes. */
            int size=c>=0xc2&&c<=0xdf?2:c>=0xe0&&c<=0xef?3:c>=0xf0&&c<=0xf4?4:0;
            int valid=size&&i+size<=n;
            for(int j=1;valid&&j<size;j++)if(((unsigned char)p[i+j]&0xc0)!=0x80)valid=0;
            if(valid&&size==3&&((c==0xe0&&(unsigned char)p[i+1]<0xa0)||(c==0xed&&(unsigned char)p[i+1]>=0xa0)))valid=0;
            if(valid&&size==4&&((c==0xf0&&(unsigned char)p[i+1]<0x90)||(c==0xf4&&(unsigned char)p[i+1]>=0x90)))valid=0;
            if(valid){gop_append(b,p+i,size);i+=size-1;}
            else{char escaped[7];snprintf(escaped,sizeof(escaped),"\\u%04x",c);gop_text(b,escaped);}
        }
        else gop_append(b,p+i,1);
    }gop_text(b,"\"");
}
static int gop_flags(t_gobj *object){
    const char *name=class_getname(pd_class(&object->g_pd));
    if(pd_class(&object->g_pd)==garray_class)return 2;
    if(!strcmp(name,"keyboard")||!strcmp(name,"slider2d")||!strcmp(name,"circle"))return 65;
    if(!strcmp(name,"gatom")||!strcmp(name,"message")||!strcmp(name,"pad"))return 1;
    if(!strcmp(name,"vu"))return 4;
    if(!strcmp(name,"numbox~"))return 8;
    if(!strcmp(name,"scope~"))return 16;
    if(!strcmp(name,"note"))return 32;
    if(!strcmp(name,"knob")||!strcmp(name,"button")||!strcmp(name,"popmenu"))return 1;
    if(!strcmp(name,"bng")||!strcmp(name,"tgl")||!strcmp(name,"hsl")||!strcmp(name,"vsl")||!strcmp(name,"hradio")||!strcmp(name,"vradio")||!strcmp(name,"nbx"))return 1;
    return 0;
}
static int runtime_hidden(t_gobj *object){
    for(unsigned i=1;i<capacity;i++)if(slots[i].feedback==object||slots[i].peak_feedback==object||slots[i].receive_feedback==object)return 1;
    for(unsigned i=1;i<gop_capacity;i++)if(gop_slots[i].feedback==object||gop_slots[i].peak_feedback==object||gop_slots[i].receive_feedback==object)return 1;
    return 0;
}
static unsigned runtime_id(t_gobj *object,t_canvas *canvas){
    for(unsigned i=1;i<capacity;i++)if(slots[i].object==object)return i;
    for(unsigned i=1;i<gop_capacity;i++)if(gop_slots[i].object==object)return 0x80000000u|i;
    unsigned i=1;while(i<gop_capacity&&gop_slots[i].object)i++;next_runtime=i;
    unsigned id=0x80000000u|i;t_slot *entry=reserve(id);if(!entry)return 0;
    entry->object=object;entry->owner=canvas;return id;
}
static void runtime_control(t_gop_json *json,t_gobj *object,t_canvas *canvas,float x,float y,int *comma){
    int flags=gop_flags(object);unsigned id=runtime_id(object,canvas);if(!id){json->failed=1;return;}
    t_binbuf *saved=binbuf_new();gobj_save(object,saved);char *source;int length;binbuf_gettext(saved,&source,&length);
    char prefix[256];snprintf(prefix,sizeof(prefix),"%s{\"id\":%u,\"x\":%g,\"y\":%g,\"flags\":%d,",*comma?",":"",id,x,y,flags);gop_text(json,prefix);
    if(flags&2){snprintf(prefix,sizeof(prefix),"\"width\":%d,\"height\":%d,\"range\":[%g,%g],",canvas->gl_pixwidth,canvas->gl_pixheight,canvas->gl_y1,canvas->gl_y2);gop_text(json,prefix);}
    if(pd_class(&object->g_pd)!=garray_class&&pd_checkobject(&object->g_pd)){t_text *text=(t_text *)object;if(text->te_binbuf&&(text->te_type==T_TEXT||text->te_type==T_MESSAGE||text->te_type==T_OBJECT)){char *display;int size;binbuf_gettext(text->te_binbuf,&display,&size);gop_text(json,"\"display\":");gop_quote(json,display,size);gop_text(json,",");freebytes(display,size);}}
#ifdef GPUI_EXT_ELSE
    if(!strcmp(class_getname(pd_class(&object->g_pd)),"popmenu")){
        gop_text(json,"\"choices\":[");int count=gpui_else_popmenu_count(object);for(int i=0;i<count&&i<1024;i++){if(i)gop_text(json,",");const char *item=gpui_else_popmenu_item(object,i);gop_quote(json,item,strlen(item));}gop_text(json,"],");
    }
#endif
    gop_text(json,"\"source\":");gop_quote(json,source,length);gop_text(json,"}");*comma=1;
    freebytes(source,length);binbuf_free(saved);if(flags)gpui_pd_bridge(id,flags);
}
static void gop_controls(t_gop_json *json,t_canvas *canvas,float dx,float dy,int depth,int *comma){
    if(depth>16)return;
    t_gobj *tail=canvas->gl_list;while(tail&&tail->g_next)tail=tail->g_next;
    for(t_gobj *object=canvas->gl_list;object;){
        t_gobj *following=object==tail?0:object->g_next;
        if(!runtime_hidden(object)){
            const char *name=class_getname(pd_class(&object->g_pd));t_text *text=(t_text *)object;
            if(pd_class(&object->g_pd)==canvas_class){
                t_canvas *child=(t_canvas *)object;
                if(child->gl_isgraph)gop_controls(json,child,dx+text->te_xpix-child->gl_xmargin,dy+text->te_ypix-child->gl_ymargin,depth+1,comma);
            }else if(pd_class(&object->g_pd)==garray_class){
                runtime_control(json,object,canvas,dx+canvas->gl_xmargin,dy+canvas->gl_ymargin,comma);
            }else if(gop_flags(object)||(!strcmp(name,"text")&&text->te_type==T_TEXT)||!strcmp(name,"cnv")){
                if(text->te_xpix>=canvas->gl_xmargin&&text->te_ypix>=canvas->gl_ymargin&&text->te_xpix<canvas->gl_xmargin+canvas->gl_pixwidth&&text->te_ypix<canvas->gl_ymargin+canvas->gl_pixheight)
                    runtime_control(json,object,canvas,dx+text->te_xpix,dy+text->te_ypix,comma);
            }
        }object=following;
    }
}
static void runtime_graph(t_gop_json *json,unsigned id,t_canvas *canvas,int *comma){
    char prefix[256];snprintf(prefix,sizeof(prefix),"%s{\"owner\":%u,\"width\":%d,\"height\":%d,\"graph\":%s,\"abstraction\":%s,\"hide_text\":%s,\"controls\":[",*comma?",":"",id,canvas->gl_isgraph?canvas->gl_pixwidth:1,canvas->gl_isgraph?canvas->gl_pixheight:1,canvas->gl_isgraph?"true":"false",canvas_isabstraction(canvas)?"true":"false",canvas->gl_hidetext?"true":"false");gop_text(json,prefix);
    int child_comma=0;if(canvas->gl_isgraph)gop_controls(json,canvas,-canvas->gl_xmargin,-canvas->gl_ymargin,0,&child_comma);
    gop_text(json,"]}");*comma=1;
}
/* Abstractions such as display dynamically replace decorative canvases.
   Check pointer membership before touching a previously observed object. */
static int live_object(t_canvas *canvas,t_gobj *wanted){
    for(t_gobj *object=canvas->gl_list;object;object=object->g_next){
        if(object==wanted)return 1;
        if(pd_class(&object->g_pd)==canvas_class&&live_object((t_canvas *)object,wanted))return 1;
    }return 0;
}
static void prune_runtime(void){
    t_canvas *root=gpui_pd_root();if(!root)return;
    for(unsigned i=1;i<gop_capacity;i++)if(gop_slots[i].object&&!live_object(root,gop_slots[i].object)){
        t_slot old=gop_slots[i];memset(gop_slots+i,0,sizeof(old));
        if(old.input_alias)pd_unbind((t_pd *)old.object,old.input_alias);
        if(old.feedback&&live_object(root,old.feedback))glist_delete(old.owner,old.feedback);
        if(old.peak_feedback&&live_object(root,old.peak_feedback))glist_delete(old.owner,old.peak_feedback);
        if(old.receive_feedback&&live_object(root,old.receive_feedback))glist_delete(old.owner,old.receive_feedback);
    }
}
const char *gpui_pd_gop_snapshot(void){
    prune_runtime();
    static char *previous;free(previous);previous=0;
    t_gop_json json={0};gop_text(&json,"[");int comma=0;
    for(unsigned id=1;id<capacity;id++)if(slots[id].object&&pd_class(&slots[id].object->g_pd)==canvas_class){
        t_canvas *canvas=(t_canvas *)slots[id].object;
        if(canvas->gl_isgraph||canvas_isabstraction(canvas))runtime_graph(&json,id,canvas,&comma);
    }
    for(unsigned i=1;i<gop_capacity;i++)if(gop_slots[i].object&&pd_class(&gop_slots[i].object->g_pd)==canvas_class){t_canvas *canvas=(t_canvas *)gop_slots[i].object;if(canvas->gl_isgraph||canvas_isabstraction(canvas))runtime_graph(&json,0x80000000u|i,canvas,&comma);}
    gop_text(&json,"]");if(json.failed){free(json.data);gpui_pd_gop_reset();return "[]";}previous=json.data;return previous;
}
/* Inspect an existing instance. No file is reloaded and no loadbang is sent. */
static void runtime_view(t_gop_json *out,unsigned id,int depth){
    t_canvas *canvas=owner(id);if(!canvas||depth>32){gop_text(out,"{}");return;}
    t_gop_json json={0};char prefix[80];snprintf(prefix,sizeof(prefix),"{\"owner\":%u,",id);gop_text(&json,prefix);gop_text(&json,"\"name\":");gop_quote(&json,canvas->gl_name->s_name,strlen(canvas->gl_name->s_name));
    gop_text(&json,",\"directory\":");const char *directory=canvas_getdir(canvas)->s_name;gop_quote(&json,directory,strlen(directory));gop_text(&json,",\"nodes\":[");
    t_gobj *tail=canvas->gl_list;while(tail&&tail->g_next)tail=tail->g_next;int comma=0;
    for(t_gobj *object=canvas->gl_list;object;){t_gobj *following=object==tail?0:object->g_next;if(!runtime_hidden(object)){
        t_text *text=(t_text *)object;int array=pd_class(&object->g_pd)==garray_class;
        runtime_control(&json,object,canvas,array?canvas->gl_xmargin:text->te_xpix,array?canvas->gl_ymargin:text->te_ypix,&comma);
    }object=following;}
    gop_text(&json,"],\"wires\":[");comma=0;t_linetraverser traverser;linetraverser_start(&traverser,canvas);
    while(linetraverser_next(&traverser))if(!runtime_hidden(&traverser.tr_ob->ob_g)&&!runtime_hidden(&traverser.tr_ob2->ob_g)){
        char wire[180];snprintf(wire,sizeof(wire),"%s{\"from\":%u,\"to\":%u,\"outlet\":%d,\"inlet\":%d}",comma?",":"",runtime_id(&traverser.tr_ob->ob_g,canvas),runtime_id(&traverser.tr_ob2->ob_g,canvas),traverser.tr_outno,traverser.tr_inno);gop_text(&json,wire);comma=1;
    }
    gop_text(&json,"],\"gops\":[");comma=0;
    for(t_gobj *object=canvas->gl_list;object;object=object->g_next)if(pd_class(&object->g_pd)==canvas_class){t_canvas *child=(t_canvas *)object;if(child->gl_isgraph||canvas_isabstraction(child))runtime_graph(&json,runtime_id(object,canvas),child,&comma);}
    gop_text(&json,"],\"extra\":[");
    if(canvas->gl_isgraph){char coords[256];snprintf(coords,sizeof(coords),"#X coords %g %g %g %g %d %d %d %d %d",canvas->gl_x1,canvas->gl_y1,canvas->gl_x2,canvas->gl_y2,canvas->gl_pixwidth,canvas->gl_pixheight,canvas->gl_hidetext?2:1,canvas->gl_xmargin,canvas->gl_ymargin);gop_quote(&json,coords,strlen(coords));}
    gop_text(&json,"],\"children\":[");comma=0;
    for(t_gobj *object=canvas->gl_list;object;object=object->g_next)if(pd_class(&object->g_pd)==canvas_class&&!canvas_isabstraction((t_canvas *)object)){if(comma)gop_text(&json,",");runtime_view(&json,runtime_id(object,canvas),depth+1);comma=1;}
    gop_text(&json,"]}");if(json.failed)out->failed=1;else gop_append(out,json.data,json.len);free(json.data);
}
const char *gpui_pd_view_snapshot(unsigned id){static char *previous;free(previous);t_gop_json json={0};runtime_view(&json,id,0);if(json.failed){free(json.data);previous=0;return "{}";}previous=json.data;return previous;
}
static void slot_values(t_slot *entries,unsigned count){
    for(unsigned i=1;i<count;i++)if(entries[i].object&&entries[i].feedback){
        t_gobj *object=entries[i].object;
        const char *name=class_getname(pd_class(&object->g_pd));
        t_float observed=0;int valid=1;
        /* Read live values without sending a bang or value into the patch.
           IEM set messages update these fields without emitting an outlet. */
        if((!strcmp(name,"hsl")||!strcmp(name,"vsl")))observed=((t_slider *)object)->x_fval;
        else if(!strcmp(name,"tgl"))observed=((t_toggle *)object)->x_on;
        else if((!strcmp(name,"hradio")||!strcmp(name,"vradio")))observed=((t_radio *)object)->x_fval;
        else if(!strcmp(name,"nbx"))observed=((t_my_numbox *)object)->x_val;
        else if(!strcmp(name,"gatom")){
            t_binbuf *value=((t_text *)object)->te_binbuf;
            if(value&&binbuf_getnatom(value)==1&&binbuf_getvec(value)->a_type==A_FLOAT)
                observed=atom_getfloat(binbuf_getvec(value));
            else valid=0;
        }
#ifdef GPUI_EXT_ELSE
        else if(!strcmp(name,"numbox~"))observed=gpui_else_numbox_value(object);
        else if(!strcmp(name,"knob"))observed=gpui_else_knob_value(object);
        else if(!strcmp(name,"button"))observed=gpui_else_button_value(object);
        else if(!strcmp(name,"popmenu"))observed=gpui_else_popmenu_value(object);
#endif
        else valid=0;
        if(valid)pd_float(&entries[i].feedback->g_pd,observed);
    }
}

void gpui_pd_gop_values(void){prune_runtime();slot_values(slots,capacity);slot_values(gop_slots,gop_capacity);}

/* [js name] requests foreground JavaScript execution. Never run JS in DSP. */
static t_class *gpui_js_class;
typedef struct { t_object object; t_symbol *name; } t_gpui_js;
static void gpui_js_bang(t_gpui_js *x){post("__GPUI_JS__:%s",x->name->s_name);}
static void *gpui_js_new(t_symbol *name){t_gpui_js *x=(t_gpui_js *)pd_new(gpui_js_class);x->name=name;return x;}
void gpui_js_setup(void){if(gpui_js_class)return;gpui_js_class=class_new(gensym("js"),(t_newmethod)gpui_js_new,0,sizeof(t_gpui_js),CLASS_DEFAULT,A_DEFSYM,0);class_addbang(gpui_js_class,gpui_js_bang);}
