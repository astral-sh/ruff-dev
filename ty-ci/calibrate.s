.globl _start
_start: mov $1000000, %rcx
.L1: dec %rcx
  jne .L1
  mov $60,%eax
  xor %edi,%edi
  syscall
