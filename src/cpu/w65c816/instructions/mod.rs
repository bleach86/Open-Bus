//! The 65C816's instructions, by what they do, as the 6502's are
//! (`mos6502::instructions`); each an `impl` of `W65C816`'s.

pub mod arithmetic {
    mod adc;
    mod cmp;
    mod cpx;
    mod cpy;
    mod sbc;
}

pub mod block_move {
    mod mvn_mvp;
}

pub mod branches {
    mod branch;
}

pub mod inc_dec {
    mod dec;
    mod dex;
    mod dey;
    mod inc;
    mod inx;
    mod iny;
}

pub mod jump_call {
    mod jmp;
    mod jsr;
    mod rts;
}

pub mod load_store {
    mod lda;
    mod ldx;
    mod ldy;
    mod sta;
    mod stx;
    mod sty;
    mod stz;
}

pub mod logical {
    mod and;
    mod bit;
    mod eor;
    mod ora;
    mod tsb_trb;
}

pub mod register_tx {
    mod register_transactions;
}

pub mod shifts {
    mod asl;
    mod lsr;
    mod rol;
    mod ror;
}

pub mod stack_ops {
    mod pea;
    mod pei;
    mod per;
    mod pha;
    mod phb;
    mod phd;
    mod phk;
    mod php;
    mod phx;
    mod phy;
    mod pla;
    mod plb;
    mod pld;
    mod plp;
    mod plx;
    mod ply;
    mod tsx;
    mod txs;
}

pub mod status_flag_changes {
    mod flags;
}

pub mod system_functions {
    mod brk;
    mod interrupt;
    mod nop;
    mod rti;
    mod wai_stp;
}

pub mod op_codes;
