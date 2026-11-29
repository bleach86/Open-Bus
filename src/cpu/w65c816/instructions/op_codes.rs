//! The 65C816's 256 opcodes, every one an instruction (WDC's datasheet,
//! its opcode matrix, Table 5-5): each its instruction and its addressing
//! mode.

use crate::cpu::w65c816::addressing::Mode;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Opcode {
    ADC,
    AND,
    ASL,
    BCC,
    BCS,
    BEQ,
    BIT,
    BMI,
    BNE,
    BPL,
    BRA,
    BRK,
    BRL,
    BVC,
    BVS,
    CLC,
    CLD,
    CLI,
    CLV,
    CMP,
    COP,
    CPX,
    CPY,
    DEC,
    DEX,
    DEY,
    EOR,
    INC,
    INX,
    INY,
    JML,
    JMP,
    JSL,
    JSR,
    LDA,
    LDX,
    LDY,
    LSR,
    MVN,
    MVP,
    NOP,
    ORA,
    PEA,
    PEI,
    PER,
    PHA,
    PHB,
    PHD,
    PHK,
    PHP,
    PHX,
    PHY,
    PLA,
    PLB,
    PLD,
    PLP,
    PLX,
    PLY,
    REP,
    ROL,
    ROR,
    RTI,
    RTL,
    RTS,
    SBC,
    SEC,
    SED,
    SEI,
    SEP,
    STA,
    STP,
    STX,
    STY,
    STZ,
    TAX,
    TAY,
    TCD,
    TCS,
    TDC,
    TRB,
    TSB,
    TSC,
    TSX,
    TXA,
    TXS,
    TXY,
    TYA,
    TYX,
    WAI,
    WDM,
    XBA,
    XCE,
}

impl Opcode {
    /// The instruction a byte is, and its addressing mode.
    pub fn decode(byte: u8) -> (Opcode, Mode) {
        TABLE[byte as usize]
    }
}

use Mode::{
    Absolute as A, AbsoluteIndexedIndirect as AIX, AbsoluteIndirect as AI,
    AbsoluteIndirectLong as AIL, AbsoluteLong as AL, AbsoluteLongX as ALX, AbsoluteX as AX,
    AbsoluteY as AY, Accumulator as Acc, BlockMove as Blk, Direct as D, DirectIndirect as DI,
    DirectIndirectLong as DIL, DirectIndirectLongY as DILY, DirectIndirectX as DIX,
    DirectIndirectY as DIY, DirectX as DX, DirectY as DY, Immediate as Imm, Implied as I,
    Relative as R, RelativeLong as RL, Stack as S, StackRelative as SR,
    StackRelativeIndirectY as SRIY,
};
use Opcode::*;

/// By rows of 16, $00 to $F0, as the matrix has them.
#[rustfmt::skip]
const TABLE: [(Opcode, Mode); 256] = [
    // $00
    (BRK, S), (ORA, DIX), (COP, S), (ORA, SR), (TSB, D), (ORA, D), (ASL, D), (ORA, DIL),
    (PHP, S), (ORA, Imm), (ASL, Acc), (PHD, S), (TSB, A), (ORA, A), (ASL, A), (ORA, AL),
    // $10
    (BPL, R), (ORA, DIY), (ORA, DI), (ORA, SRIY), (TRB, D), (ORA, DX), (ASL, DX), (ORA, DILY),
    (CLC, I), (ORA, AY), (INC, Acc), (TCS, I), (TRB, A), (ORA, AX), (ASL, AX), (ORA, ALX),
    // $20
    (JSR, A), (AND, DIX), (JSL, AL), (AND, SR), (BIT, D), (AND, D), (ROL, D), (AND, DIL),
    (PLP, S), (AND, Imm), (ROL, Acc), (PLD, S), (BIT, A), (AND, A), (ROL, A), (AND, AL),
    // $30
    (BMI, R), (AND, DIY), (AND, DI), (AND, SRIY), (BIT, DX), (AND, DX), (ROL, DX), (AND, DILY),
    (SEC, I), (AND, AY), (DEC, Acc), (TSC, I), (BIT, AX), (AND, AX), (ROL, AX), (AND, ALX),
    // $40
    (RTI, S), (EOR, DIX), (WDM, I), (EOR, SR), (MVP, Blk), (EOR, D), (LSR, D), (EOR, DIL),
    (PHA, S), (EOR, Imm), (LSR, Acc), (PHK, S), (JMP, A), (EOR, A), (LSR, A), (EOR, AL),
    // $50
    (BVC, R), (EOR, DIY), (EOR, DI), (EOR, SRIY), (MVN, Blk), (EOR, DX), (LSR, DX), (EOR, DILY),
    (CLI, I), (EOR, AY), (PHY, S), (TCD, I), (JML, AL), (EOR, AX), (LSR, AX), (EOR, ALX),
    // $60
    (RTS, S), (ADC, DIX), (PER, S), (ADC, SR), (STZ, D), (ADC, D), (ROR, D), (ADC, DIL),
    (PLA, S), (ADC, Imm), (ROR, Acc), (RTL, S), (JMP, AI), (ADC, A), (ROR, A), (ADC, AL),
    // $70
    (BVS, R), (ADC, DIY), (ADC, DI), (ADC, SRIY), (STZ, DX), (ADC, DX), (ROR, DX), (ADC, DILY),
    (SEI, I), (ADC, AY), (PLY, S), (TDC, I), (JMP, AIX), (ADC, AX), (ROR, AX), (ADC, ALX),
    // $80
    (BRA, R), (STA, DIX), (BRL, RL), (STA, SR), (STY, D), (STA, D), (STX, D), (STA, DIL),
    (DEY, I), (BIT, Imm), (TXA, I), (PHB, S), (STY, A), (STA, A), (STX, A), (STA, AL),
    // $90
    (BCC, R), (STA, DIY), (STA, DI), (STA, SRIY), (STY, DX), (STA, DX), (STX, DY), (STA, DILY),
    (TYA, I), (STA, AY), (TXS, I), (TXY, I), (STZ, A), (STA, AX), (STZ, AX), (STA, ALX),
    // $A0
    (LDY, Imm), (LDA, DIX), (LDX, Imm), (LDA, SR), (LDY, D), (LDA, D), (LDX, D), (LDA, DIL),
    (TAY, I), (LDA, Imm), (TAX, I), (PLB, S), (LDY, A), (LDA, A), (LDX, A), (LDA, AL),
    // $B0
    (BCS, R), (LDA, DIY), (LDA, DI), (LDA, SRIY), (LDY, DX), (LDA, DX), (LDX, DY), (LDA, DILY),
    (CLV, I), (LDA, AY), (TSX, I), (TYX, I), (LDY, AX), (LDA, AX), (LDX, AY), (LDA, ALX),
    // $C0
    (CPY, Imm), (CMP, DIX), (REP, Imm), (CMP, SR), (CPY, D), (CMP, D), (DEC, D), (CMP, DIL),
    (INY, I), (CMP, Imm), (DEX, I), (WAI, I), (CPY, A), (CMP, A), (DEC, A), (CMP, AL),
    // $D0
    (BNE, R), (CMP, DIY), (CMP, DI), (CMP, SRIY), (PEI, S), (CMP, DX), (DEC, DX), (CMP, DILY),
    (CLD, I), (CMP, AY), (PHX, S), (STP, I), (JML, AIL), (CMP, AX), (DEC, AX), (CMP, ALX),
    // $E0
    (CPX, Imm), (SBC, DIX), (SEP, Imm), (SBC, SR), (CPX, D), (SBC, D), (INC, D), (SBC, DIL),
    (INX, I), (SBC, Imm), (NOP, I), (XBA, I), (CPX, A), (SBC, A), (INC, A), (SBC, AL),
    // $F0
    (BEQ, R), (SBC, DIY), (SBC, DI), (SBC, SRIY), (PEA, S), (SBC, DX), (INC, DX), (SBC, DILY),
    (SED, I), (SBC, AY), (PLX, S), (XCE, I), (JSR, AIX), (SBC, AX), (INC, AX), (SBC, ALX),
];
