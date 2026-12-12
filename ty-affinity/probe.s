.globl _start
.text
_start:
mov $1000000,%ecx
1: dec %ecx
jnz 1b
mov $60,%eax
xor %edi,%edi
syscall
