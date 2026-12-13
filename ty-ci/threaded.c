#include <pthread.h>
#include <stdlib.h>
static void *run(void *arg) {
    asm volatile ("1: decq %%rcx; jne 1b" : "+c"(arg) : : "cc");
    return 0;
}
int main(int argc, char **argv) {
    long n = atol(argv[1]);
    pthread_t workers[4];
    for (int i = 0; i < 4; i++) pthread_create(&workers[i], NULL, run, (void *) n);
    for (int i = 0; i < 4; i++) pthread_join(workers[i], NULL);
    return 0;
}
