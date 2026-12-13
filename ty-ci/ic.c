#include "dr_api.h"
static reg_id_t segment;
static uint offset;
static int64 total;
static void start(void *ctx) {
    int64 *count = (int64*)((byte*)dr_get_dr_segment_base(segment) + offset);
    *count = 0;
    dr_set_tls_field(ctx, count);
}
static void finish(void *ctx) {
    int64 n = *(int64*)dr_get_tls_field(ctx);
    dr_atomic_add64_return_sum(&total,n);
    dr_fprintf(STDERR,"Thread %d: %lld\n", dr_get_thread_id(ctx),(long long)n);
}
static void report(void) {
    dr_fprintf(STDERR,"DynamoRIO total %lld\n",(long long)total);
}
// Add the number of original application instructions in each executed basic block.
// LEA preserves application flags. The counter lives in the current thread's TLS.
static dr_emit_flags_t block(void *ctx, void *tag, instrlist_t *bb, bool trace, bool trans) {
    instr_t *first=instrlist_first_app(bb);
    if(!first) return DR_EMIT_DEFAULT;
    int n=0;
    for(instr_t *i=first;i;i=instr_get_next_app(i)) ++n;
    dr_save_reg(ctx,bb,first,DR_REG_RAX,SPILL_SLOT_1);
    dr_insert_read_raw_tls(ctx,bb,first,segment,offset,DR_REG_RAX);
    instrlist_meta_preinsert(bb, first, INSTR_CREATE_lea(ctx,opnd_create_reg(DR_REG_RAX),opnd_create_base_disp(DR_REG_RAX,DR_REG_NULL,0,n,OPSZ_lea)));
    dr_insert_write_raw_tls(ctx,bb,first,segment,offset,DR_REG_RAX);
    dr_restore_reg(ctx,bb,first,DR_REG_RAX,SPILL_SLOT_1);
    return DR_EMIT_DEFAULT;
}
DR_EXPORT void dr_client_main(client_id_t id, int argc, const char **argv) {
    if (!dr_raw_tls_calloc(&segment,&offset,1,0)) dr_abort();
    dr_register_thread_init_event(start);
    dr_register_thread_exit_event(finish);
    dr_register_exit_event(report);
    dr_register_bb_event(block);
}
