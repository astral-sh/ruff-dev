.global _start
_start:
 mov $100000, %ecx
loop:
 dec %ecx
 jnz loop
 mov $60,%eax
 xor %edi,%edi
 syscall
