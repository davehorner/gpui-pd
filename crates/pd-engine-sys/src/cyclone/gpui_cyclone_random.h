/* MIT. Independent random interface; no upstream random helper code. */
#include <stdint.h>
typedef struct { uint32_t s1,s2,s3; } t_cyrandom_state;
static int cyrandom_get_id(void){static int id;return ++id;}
static int cyget_seed(t_symbol *s,int ac,t_atom *av,int id){(void)s;return ac&&av->a_type==A_FLOAT?(int)atom_getfloat(av):id;}
static void cyrandom_init(t_cyrandom_state *r,int seed){r->s1=(uint32_t)seed+1;r->s2=r->s3=0;}
static uint32_t cyrandom_trand(uint32_t *a,uint32_t *b,uint32_t *c){(void)b;(void)c;*a=*a*1664525u+1013904223u;return *a;}
static float cyrandom_frand(uint32_t *a,uint32_t *b,uint32_t *c){return (float)((cyrandom_trand(a,b,c)>>8)*(2.0/16777216.0)-1.0);}
