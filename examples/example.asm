; Example assembly program for
; Demonstrates arithmetic and string operations

; Push two integers and add them: 10 + 20 = 30
ICONST 10
ICONST 20
IADD

; Multiply result by 3: 30 * 3 = 90
ICONST 3
IMUL

; Subtraction example: 100 - 25 = 75
ICONST 25
ICONST 100
ISUB
PRINT

; Load and print a string constant
LOADCONST "Hello, Cabbage VM!"
PRINT

; Stop execution
HALT
