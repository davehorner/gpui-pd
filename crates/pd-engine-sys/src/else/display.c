/* MIT. Independent embedded display adapter using vanilla cnv/GOP rendering.
 * No Lua runtime or upstream Lua implementation is used. */
#include "m_pd.h"
#include "g_canvas.h"
#include <stdlib.h>
#include <string.h>
#include <stdio.h>

typedef struct {
    t_object object;
    t_canvas *canvas;
    t_symbol *receiver;
    int width, font, hidesel, noflash;
    float rate;
    unsigned bg, fg, flash;
    t_clock *clock;
} t_display_state;
static t_class *display_state_class;
static void send(t_display_state *x,const char *selector,int n,t_atom *a){
    if(x->receiver->s_thing)pd_typedmess(x->receiver->s_thing,gensym(selector),n,a);
}
static void colors(t_display_state *x,unsigned bg){
    char background[16],foreground[16];t_atom a[3];
    snprintf(background,sizeof(background),"#%06x",bg);snprintf(foreground,sizeof(foreground),"#%06x",x->fg);
    SETSYMBOL(a,gensym(background));SETSYMBOL(a+1,gensym(foreground));SETSYMBOL(a+2,gensym(foreground));send(x,"color",3,a);
}
static void unflash(t_display_state *x){colors(x,x->bg);}
static void geometry(t_display_state *x,int chars){
    int width=6+(x->width?x->width:chars)*x->font*0.62f;if(width<14)width=14;if(width>4096)width=4096;
    int height=x->font+8;t_atom a[9];
    SETFLOAT(a,width);SETFLOAT(a+1,height);send(x,"vis_size",2,a);
    SETFLOAT(a,0);SETFLOAT(a+1,x->font);send(x,"label_font",2,a);
    SETFLOAT(a,3);SETFLOAT(a+1,height/2);send(x,"label_pos",2,a);
    float values[]={0,1,1,-1,width,height,2,0,0};
    for(int i=0;i<9;i++)SETFLOAT(a+i,values[i]);pd_typedmess((t_pd*)x->canvas,gensym("coords"),9,a);
}
static void display_message(t_display_state *x,t_symbol *s,int argc,t_atom *argv){
    t_binbuf *b=binbuf_new();t_atom selector;
    if(s!=&s_float&&!(x->hidesel&&(s==&s_symbol||s==&s_list))){SETSYMBOL(&selector,s);binbuf_add(b,1,&selector);}
    binbuf_add(b,argc,argv);char *text;int length;binbuf_gettext(b,&text,&length);
    /* Literal display text, without Pd's serialization escapes. */
    char *label=malloc(length+1);int n=0;
    if(label){for(int i=0;i<length;i++){if(text[i]=='\\'&&i+1<length)i++;label[n++]=text[i];}label[n]=0;
        int visible=n;if(x->width&&visible>x->width)visible=x->width;
        /* Avoid cutting a UTF-8 continuation byte. */
        while(visible<n&&visible>0&&((unsigned char)label[visible]&0xc0)==0x80)visible--;
        label[visible]=0;t_atom a;SETSYMBOL(&a,gensym(label));send(x,"label",1,&a);geometry(x,visible);free(label);
    }
    freebytes(text,length);binbuf_free(b);
    if(!x->noflash){colors(x,x->flash);clock_delay(x->clock,x->rate);}
}
static void display_float(t_display_state*x,t_floatarg f){t_atom a;SETFLOAT(&a,f);display_message(x,&s_float,1,&a);}
static void display_symbol(t_display_state*x,t_symbol*s){t_atom a;SETSYMBOL(&a,s);display_message(x,&s_symbol,1,&a);}
static void display_bang(t_display_state*x){display_message(x,&s_bang,0,0);}
static void display_load(t_display_state*x,t_floatarg action){if(action==LB_LOAD){geometry(x,0);colors(x,x->bg);}}
static unsigned color_arg(t_atom*a,unsigned fallback){
    if(a->a_type==A_SYMBOL){const char*s=atom_getsymbol(a)->s_name;if(s[0]=='#'&&strlen(s)==7){char*end;unsigned n=strtoul(s+1,&end,16);if(!*end)return n;}}
    return fallback;
}
static void *display_new(t_floatarg id){
    t_display_state*x=(t_display_state*)pd_new(display_state_class);x->canvas=canvas_getrootfor(canvas_getcurrent());
    char receiver[64];snprintf(receiver,sizeof(receiver),"%d-display",(int)id);x->receiver=gensym(receiver);
    x->font=12;x->rate=100;x->bg=0xe0e0e0;x->fg=0x404040;x->flash=0x4a4f51;
    int count;t_atom*args;canvas_setcurrent(x->canvas);canvas_getargs(&count,&args);canvas_unsetcurrent(x->canvas);
    if(count&&args->a_type==A_FLOAT){
        float width=atom_getfloat(args);x->width=width>0&&width<=1024?(int)width:0;
        if(count>1)x->rate=atom_getfloat(args+1);
        if(count>=16){x->noflash=atom_getfloat(args+2)!=0;x->hidesel=atom_getfloat(args+4)!=0;
            unsigned *dest[]={&x->bg,&x->flash,&x->fg};for(int c=0;c<3;c++){unsigned rgb=0;for(int j=0;j<3;j++){int v=atom_getfloat(args+5+c*3+j);rgb=(rgb<<8)|(v<0?0:v>255?255:v);}*dest[c]=rgb;}
            int font=atom_getfloat(args+14);if(font>=6&&font<=64)x->font=font;
        }
    }else for(int i=0;i<count;i++){
        const char*flag=atom_getsymbol(args+i)->s_name;
        if(!strcmp(flag,"-hidesel"))x->hidesel=1;
        else if(!strcmp(flag,"-noflash"))x->noflash=1;
        else if(!strcmp(flag,"-theme")){} /* host's default light Pd palette */
        else if(!strcmp(flag,"-transparent"))x->bg=0xffffff; /* opaque Pd canvas */
        else if(i+1<count){
            if(!strcmp(flag,"-fontsize")){int f=atom_getfloat(args+(++i));if(f>=6&&f<=64)x->font=f;}
            else if(!strcmp(flag,"-bgcolor"))x->bg=color_arg(args+(++i),x->bg);
            else if(!strcmp(flag,"-fgcolor"))x->fg=color_arg(args+(++i),x->fg);
            else if(!strcmp(flag,"-flashcolor"))x->flash=color_arg(args+(++i),x->flash);
        }
    }
    if(x->rate<1||x->rate>60000)x->rate=100;
    x->clock=clock_new(x,(t_method)unflash);return x;
}
static void display_free(t_display_state*x){clock_free(x->clock);}
void gpui_else_display_setup(void){
    display_state_class=class_new(gensym("gpui/display-state"),(t_newmethod)display_new,(t_method)display_free,sizeof(t_display_state),CLASS_DEFAULT,A_FLOAT,0);
    class_addanything(display_state_class,display_message);class_addfloat(display_state_class,display_float);
    class_addsymbol(display_state_class,display_symbol);class_addbang(display_state_class,display_bang);
    class_addlist(display_state_class,display_message);
    class_addmethod(display_state_class,(t_method)display_load,gensym("loadbang"),A_DEFFLOAT,0);
}
