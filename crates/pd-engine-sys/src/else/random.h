/* MIT. Independent seeded generator interface; no upstream random code. */
#include <stdint.h>
typedef struct {uint32_t s1,s2,s3;} t_random_state;
int random_get_id(void);
void random_init(t_random_state *,int);
int get_seed(t_symbol *,int,t_atom *,int);
uint32_t random_trand(uint32_t *,uint32_t *,uint32_t *);
float random_frand(uint32_t *,uint32_t *,uint32_t *);

/* Count leading zero bits portably, including the all-zero word. */
static inline unsigned int gpui_random_clz(uint32_t value){unsigned int n=0;if(!value)return 32;while(!(value&0x80000000u)){n++;value<<=1;}return n;}
#define CLZ(value) gpui_random_clz((uint32_t)(value))
