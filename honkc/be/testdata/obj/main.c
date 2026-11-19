/* be/obj's x86-64 link test (honkc/be/obj/test.honk): calls into the
   object test_objs::x64 writes, which calls hook back through the PLT. */
#include <stdint.h>
#include <stdio.h>

int answer(void);
int call_hook(int x);
const char *get_msg(void);
int fallback(void);
extern int counter;
extern const char *msg_ptr;
extern int small;
extern char zeros[32];

int hook(int x) { return x * 3 + 1; }

int main(void) {
    int z = small;
    for (int i = 0; i < 32; i++) z |= zeros[i];
    printf("answer %d\n", answer());
    printf("call_hook %d\n", call_hook(7));
    printf("get_msg %s\n", get_msg());
    printf("msg_ptr %s\n", msg_ptr);
    printf("same %d\n", get_msg() == msg_ptr);
    printf("counter %d\n", counter);
    printf("fallback %d\n", fallback());
    printf("bss %d aligned %d\n", z, (int)((uintptr_t)zeros % 16));
    return answer();
}
