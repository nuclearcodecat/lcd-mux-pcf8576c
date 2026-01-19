#![no_main]
#![no_std]
#![deny(unsafe_code)]

use cortex_m_rt::entry;
use defmt::{Format, error, info};
use defmt_rtt as _;
use panic_probe as _;

use stm32f1xx_hal::{
	i2c::{self, Address, I2c},
	pac::{self},
	prelude::*,
	rcc::Config,
};

macro_rules! lastcmd {
	($i:literal) => {
		$i & 0b01111111
	};
}

struct I2cError(i2c::Error);
impl Format for I2cError {
	fn format(&self, f: defmt::Formatter) {
		match self.0 {
			i2c::Error::Overrun => defmt::write!(f, "overrun"),
			i2c::Error::NoAcknowledge(no_acknowledge_source) => {
				match no_acknowledge_source {
					i2c::NoAcknowledgeSource::Address => defmt::write!(f, "nak addr"),
					i2c::NoAcknowledgeSource::Data => defmt::write!(f, "nak data"),
					i2c::NoAcknowledgeSource::Unknown => defmt::write!(f, "nak unknown"),
				};
			}
			i2c::Error::Timeout => defmt::write!(f, "timeout"),
			i2c::Error::Bus => defmt::write!(f, "bus"),
			i2c::Error::Crc => defmt::write!(f, "crc"),
			i2c::Error::ArbitrationLoss => defmt::write!(f, "arbitration loss"),
			_ => todo!(),
		}
	}
}

#[entry]
fn main() -> ! {
	let cp = cortex_m::Peripherals::take().unwrap();
	let dp = pac::Peripherals::take().unwrap();

	let mut flash = dp.FLASH.constrain();
	let mut rcc = dp
		.RCC
		.constrain()
		.freeze(Config::hse(8.MHz()), &mut flash.acr);
	let mut gpioc = dp.GPIOC.split(&mut rcc);
	let mut gpiob = dp.GPIOB.split(&mut rcc);

	let mut led = gpioc.pc13.into_push_pull_output(&mut gpioc.crh);
	let scl = gpiob.pb10.into_alternate_open_drain(&mut gpiob.crh);
	let sda = gpiob.pb11.into_alternate_open_drain(&mut gpiob.crh);

	let mut delay = cp.SYST.delay(&rcc.clocks);

	delay.delay_ms(50u16);

	let mut i2c = I2c::new(
		dp.I2C2,
		(scl, sda),
		i2c::Mode::Standard {
			frequency: 100.kHz(),
		},
		&mut rcc,
	);

	let mut found_addr = None;
	for addr_ in 0x08..=0x77 {
		let addr = Address::Seven(addr_);
		if i2c.write(addr, &[0]).is_ok() {
			info!("found a device at 0b{:07b}", addr_);
			found_addr = Some(addr);
		}
	}
	if found_addr.is_none() {
		info!("no device found");
		loop {
			delay.delay_ms(500u16);
			led.toggle();
		}
	}
	let devaddr = found_addr.unwrap();

	const CLEAR_CMDS: &[u8] = &[
		// normal power mode, enable display, 1/3 bias, 1:4 mux mode
		0b11001000,
		// load data pointer 0
		0b10000000,
		// no blinking
		lastcmd!(0b11110000),
	];
	// 40 cols total in ram over two bc mux mode 1:4 puts first nibble in n col and next nibble in n+1 col
	const LEN: usize = CLEAR_CMDS.len() + (30 / 2);
	let mut clear_cmds_full: [u8; LEN] = [1; LEN];
	clear_cmds_full[..CLEAR_CMDS.len()].copy_from_slice(CLEAR_CMDS);

	match i2c.write(devaddr, &clear_cmds_full) {
		Ok(_) => {
			info!("written");
		}
		Err(er) => {
			error!("{}", I2cError(er));
		}
	};

	delay.delay_ms(2000u16);

	let write_cmds: &[u8] = &[
		// normal power mode, enable display, 1/3 bias, 1:4 mux mode
		// 0b11001000,
		// load data pointer 0
		0b10000000,
		// enable blinking at freq "2"
		lastcmd!(0b11110010),
		// data
		0b00000010,
	];

	match i2c.write(devaddr, write_cmds) {
		Ok(_) => {
			info!("written blinky");
		}
		Err(er) => {
			error!("{}", I2cError(er));
		}
	};

	loop {
		delay.delay_ms(500u16);
		led.toggle();
	}
}
