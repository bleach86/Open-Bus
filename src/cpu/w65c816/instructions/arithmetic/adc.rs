use crate::cpu::bus::Bus;
use crate::cpu::w65c816::W65C816;
use crate::cpu::w65c816::addressing::Mode;

impl<B: Bus> W65C816<B> {
    pub(crate) fn adc(&mut self, mode: Mode) {
        let wide = !self.status.memory_8bit;
        let value = self.load(mode, wide);
        self.add(value, wide, false);
    }

    /// ADC, or SBC (`subtract`): the operand's complement added. In
    /// decimal mode a digit at a time, each corrected as it's carried out
    /// of; V from the result before the top digit's correction, N and Z
    /// from the result, as the 65C816 has them valid.
    pub(crate) fn add(&mut self, value: u16, wide: bool, subtract: bool) {
        let (mask, top, digits) = if wide {
            (0xFFFF_i32, 0x8000_i32, 4)
        } else {
            (0xFF, 0x80, 2)
        };
        let a = self.a as i32 & mask;
        let data = if subtract {
            !value as i32 & mask
        } else {
            value as i32 & mask
        };
        let mut carry = self.status.carry as i32;
        let decimal = self.status.decimal_mode;
        let mut result;
        if !decimal {
            result = a + data + carry;
        } else {
            result = 0;
            for digit in 0..digits {
                let shift = 4 * digit;
                let below = (1 << shift) - 1;
                result = (a & (0xF << shift))
                    + (data & (0xF << shift))
                    + (carry << shift)
                    + (result & below);
                if digit < digits - 1 {
                    let full = (0xF << shift) | below;
                    if subtract {
                        if result <= full {
                            result -= 0x6 << shift;
                        }
                    } else if result > ((0x9 << shift) | below) {
                        result += 0x6 << shift;
                    }
                    carry = (result > full) as i32;
                }
            }
        }
        self.status.overflow = !(a ^ data) & (a ^ result) & top != 0;
        if decimal {
            let shift = 4 * (digits - 1);
            if subtract {
                if result <= mask {
                    result -= 0x6 << shift;
                }
            } else if result > ((0x9 << shift) | ((1 << shift) - 1)) {
                result += 0x6 << shift;
            }
        }
        self.status.carry = result > mask;
        self.set_a((result & mask) as u16);
    }
}
