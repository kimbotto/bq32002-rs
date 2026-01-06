#![no_std]

//! BQ32002 Real-Time Clock (RTC) Driver
//!
//! The BQ32002 is an I2C real-time clock with:
//! - Time and calendar (seconds, minutes, hours, day, date, month, year, century)
//! - Automatic leap year compensation
//! - Century flag
//! - 56 bytes of general-purpose SRAM
//! - Trickle charge circuit for backup battery/capacitor
//! - I2C address: 0x68

use embedded_hal_async::i2c::I2c;

/// BQ32002 errors
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum Bq32002Error<E> {
    /// I2C communication error
    I2c(E),
    /// Invalid time/date value
    InvalidValue,
    /// Invalid register address
    InvalidRegister,
}

/// Date and time error
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum DateTimeError {
    InvalidValue,
}

impl<E> From<DateTimeError> for Bq32002Error<E> {
    fn from(_: DateTimeError) -> Self {
        Bq32002Error::InvalidValue
    }
}

/// BQ32002 RTC driver
pub struct BQ32002<I2C> {
    /// I2C interface
    i2c: I2C,
    /// I2C device address (typically 0x68)
    device_addr: u8,
}

/// Date and time structure
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct DateTime {
    /// Year (0-99, add century for full year)
    pub year: u8,
    /// Month (1-12)
    pub month: u8,
    /// Day of month (1-31)
    pub day: u8,
    /// Day of week (1-7, 1=Sunday)
    pub weekday: u8,
    /// Hours (0-23)
    pub hours: u8,
    /// Minutes (0-59)
    pub minutes: u8,
    /// Seconds (0-59)
    pub seconds: u8,
    /// Century flag (0 = 19xx, 1 = 20xx, 2 = 21xx, etc.)
    pub century: u8,
}

impl DateTime {
    /// Create a new DateTime
    pub fn new(
        year: u8,
        month: u8,
        day: u8,
        weekday: u8,
        hours: u8,
        minutes: u8,
        seconds: u8,
        century: u8,
    ) -> Result<Self, DateTimeError> {
        // Basic validation
        if month < 1 || month > 12 {
            return Err(DateTimeError::InvalidValue);
        }
        if day < 1 || day > 31 {
            return Err(DateTimeError::InvalidValue);
        }
        if weekday < 1 || weekday > 7 {
            return Err(DateTimeError::InvalidValue);
        }
        if hours > 23 {
            return Err(DateTimeError::InvalidValue);
        }
        if minutes > 59 {
            return Err(DateTimeError::InvalidValue);
        }
        if seconds > 59 {
            return Err(DateTimeError::InvalidValue);
        }

        Ok(Self {
            year,
            month,
            day,
            weekday,
            hours,
            minutes,
            seconds,
            century,
        })
    }

    /// Get the full year (century * 100 + year)
    pub fn full_year(&self) -> u16 {
        (self.century as u16) * 100 + (self.year as u16)
    }
}

/// Trickle charge configuration
#[derive(Debug, Clone, Copy)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum TrickleCharge {
    /// Trickle charge disabled
    Disabled,
    /// 250Ω resistor, diode enabled
    R250Diode,
    /// 2kΩ resistor, diode enabled
    R2KDiode,
    /// 4kΩ resistor, diode enabled
    R4KDiode,
    /// 250Ω resistor, no diode
    R250NoDiode,
    /// 2kΩ resistor, no diode
    R2KNoDiode,
    /// 4kΩ resistor, no diode
    R4KNoDiode,
}

impl TrickleCharge {
    fn to_register_value(&self) -> u8 {
        match self {
            TrickleCharge::Disabled => 0x00,
            TrickleCharge::R250Diode => 0xA5,
            TrickleCharge::R2KDiode => 0xA6,
            TrickleCharge::R4KDiode => 0xA7,
            TrickleCharge::R250NoDiode => 0xA9,
            TrickleCharge::R2KNoDiode => 0xAA,
            TrickleCharge::R4KNoDiode => 0xAB,
        }
    }
}

// BQ32002 Register addresses
#[allow(dead_code)]
const REG_SECONDS: u8 = 0x00;
#[allow(dead_code)]
const REG_MINUTES: u8 = 0x01;
#[allow(dead_code)]
const REG_CENT_HOURS: u8 = 0x02;
#[allow(dead_code)]
const REG_DAY: u8 = 0x03;
#[allow(dead_code)]
const REG_DATE: u8 = 0x04;
#[allow(dead_code)]
const REG_MONTH: u8 = 0x05;
#[allow(dead_code)]
const REG_YEARS: u8 = 0x06;
#[allow(dead_code)]
const REG_CAL_CFG1: u8 = 0x07;
#[allow(dead_code)]
const REG_TCH2: u8 = 0x08;
#[allow(dead_code)]
const REG_CFG2: u8 = 0x09;
#[allow(dead_code)]
const REG_SFKEY1: u8 = 0x20;
#[allow(dead_code)]
const REG_SFKEY2: u8 = 0x21;
#[allow(dead_code)]
const REG_SFR: u8 = 0x22;

// SRAM addresses (0x0A to 0x3F = 54 bytes)
#[allow(dead_code)]
const SRAM_START: u8 = 0x0A;
#[allow(dead_code)]
const SRAM_SIZE: usize = 54;

impl<I2C, E> BQ32002<I2C>
where
    I2C: I2c<Error = E>,
{
    /// Default I2C address
    pub const DEFAULT_ADDRESS: u8 = 0x68;

    /// Create a new BQ32002 driver instance
    ///
    /// # Parameters
    /// - `i2c`: I2C interface
    /// - `device_addr`: I2C device address (typically 0x68)
    pub fn new(i2c: I2C, device_addr: u8) -> Self {
        Self { i2c, device_addr }
    }

    /// Create a new BQ32002 driver with default address (0x68)
    pub fn new_default(i2c: I2C) -> Self {
        Self::new(i2c, Self::DEFAULT_ADDRESS)
    }

    /// Destroy the driver and return the I2C interface
    pub fn destroy(self) -> I2C {
        self.i2c
    }

    /// Read the current date and time
    pub async fn read_datetime(&mut self) -> Result<DateTime, Bq32002Error<E>> {
        // Read all time/date registers in one transaction
        let mut buffer = [0u8; 7];
        self.read_registers(REG_SECONDS, &mut buffer).await?;

        // Decode BCD values
        let seconds = Self::bcd_to_bin(buffer[0] & 0x7F); // Bit 7 is ST (stop)
        let minutes = Self::bcd_to_bin(buffer[1] & 0x7F);
        let hours = Self::bcd_to_bin(buffer[2] & 0x3F); // Bits 6-7 are century
        let century = (buffer[2] >> 6) & 0x03;
        let weekday = Self::bcd_to_bin(buffer[3] & 0x07);
        let day = Self::bcd_to_bin(buffer[4] & 0x3F);
        let month = Self::bcd_to_bin(buffer[5] & 0x1F);
        let year = Self::bcd_to_bin(buffer[6]);

        Ok(DateTime {
            year,
            month,
            day,
            weekday,
            hours,
            minutes,
            seconds,
            century,
        })
    }

    /// Set the date and time
    pub async fn set_datetime(&mut self, dt: &DateTime) -> Result<(), Bq32002Error<E>> {
        // Prepare BCD encoded values
        let mut buffer = [0u8; 7];
        buffer[0] = Self::bin_to_bcd(dt.seconds); // ST bit will be 0 (clock running)
        buffer[1] = Self::bin_to_bcd(dt.minutes);
        buffer[2] = Self::bin_to_bcd(dt.hours) | ((dt.century & 0x03) << 6);
        buffer[3] = Self::bin_to_bcd(dt.weekday);
        buffer[4] = Self::bin_to_bcd(dt.day);
        buffer[5] = Self::bin_to_bcd(dt.month);
        buffer[6] = Self::bin_to_bcd(dt.year);

        // Write all time/date registers
        self.write_registers(REG_SECONDS, &buffer).await?;

        Ok(())
    }

    /// Start the clock (clear STOP bit)
    pub async fn start_clock(&mut self) -> Result<(), Bq32002Error<E>> {
        let mut seconds = self.read_register(REG_SECONDS).await?;
        seconds &= 0x7F; // Clear bit 7 (STOP)
        self.write_register(REG_SECONDS, seconds).await
    }

    /// Stop the clock (set STOP bit)
    pub async fn stop_clock(&mut self) -> Result<(), Bq32002Error<E>> {
        let mut seconds = self.read_register(REG_SECONDS).await?;
        seconds |= 0x80; // Set bit 7 (STOP)
        self.write_register(REG_SECONDS, seconds).await
    }

    /// Check if clock is stopped
    pub async fn is_clock_stopped(&mut self) -> Result<bool, Bq32002Error<E>> {
        let seconds = self.read_register(REG_SECONDS).await?;
        Ok((seconds & 0x80) != 0)
    }

    /// Configure trickle charge circuit
    ///
    /// # Parameters
    /// - `config`: Trickle charge configuration
    pub async fn set_trickle_charge(&mut self, config: TrickleCharge) -> Result<(), Bq32002Error<E>> {
        self.write_register(REG_TCH2, config.to_register_value())
            .await
    }

    /// Write data to SRAM
    ///
    /// # Parameters
    /// - `offset`: Offset in SRAM (0-53)
    /// - `data`: Data to write
    pub async fn write_sram(&mut self, offset: u8, data: &[u8]) -> Result<(), Bq32002Error<E>> {
        if offset as usize + data.len() > SRAM_SIZE {
            return Err(Bq32002Error::InvalidRegister);
        }

        self.write_registers(SRAM_START + offset, data).await
    }

    /// Read data from SRAM
    ///
    /// # Parameters
    /// - `offset`: Offset in SRAM (0-53)
    /// - `buffer`: Buffer to store read data
    pub async fn read_sram(&mut self, offset: u8, buffer: &mut [u8]) -> Result<(), Bq32002Error<E>> {
        if offset as usize + buffer.len() > SRAM_SIZE {
            return Err(Bq32002Error::InvalidRegister);
        }

        self.read_registers(SRAM_START + offset, buffer).await
    }

    /// Enable calibration mode
    pub async fn enable_calibration(&mut self) -> Result<(), Bq32002Error<E>> {
        let mut cal_cfg1 = self.read_register(REG_CAL_CFG1).await?;
        cal_cfg1 |= 0x80; // Set CAL bit
        self.write_register(REG_CAL_CFG1, cal_cfg1).await
    }

    /// Disable calibration mode
    pub async fn disable_calibration(&mut self) -> Result<(), Bq32002Error<E>> {
        let mut cal_cfg1 = self.read_register(REG_CAL_CFG1).await?;
        cal_cfg1 &= 0x7F; // Clear CAL bit
        self.write_register(REG_CAL_CFG1, cal_cfg1).await
    }

    /// Set calibration value
    ///
    /// # Parameters
    /// - `value`: Calibration value (0-31, see datasheet for details)
    pub async fn set_calibration(&mut self, value: u8) -> Result<(), Bq32002Error<E>> {
        if value > 31 {
            return Err(Bq32002Error::InvalidValue);
        }

        let mut cal_cfg1 = self.read_register(REG_CAL_CFG1).await?;
        cal_cfg1 = (cal_cfg1 & 0xE0) | (value & 0x1F);
        self.write_register(REG_CAL_CFG1, cal_cfg1).await
    }

    /// Read a single register
    async fn read_register(&mut self, reg: u8) -> Result<u8, Bq32002Error<E>> {
        let mut buffer = [0u8; 1];
        self.read_registers(reg, &mut buffer).await?;
        Ok(buffer[0])
    }

    /// Write a single register
    async fn write_register(&mut self, reg: u8, value: u8) -> Result<(), Bq32002Error<E>> {
        self.write_registers(reg, &[value]).await
    }

    /// Read multiple registers sequentially
    async fn read_registers(&mut self, start_reg: u8, buffer: &mut [u8]) -> Result<(), Bq32002Error<E>> {
        self.i2c
            .write_read(self.device_addr, &[start_reg], buffer)
            .await
            .map_err(Bq32002Error::I2c)
    }

    /// Write multiple registers sequentially
    async fn write_registers(&mut self, start_reg: u8, data: &[u8]) -> Result<(), Bq32002Error<E>> {
        // Prepare write buffer: [reg_addr, data...]
        let mut write_buf = heapless::Vec::<u8, 64>::new();
        write_buf.push(start_reg).map_err(|_| Bq32002Error::InvalidValue)?;
        write_buf.extend_from_slice(data).map_err(|_| Bq32002Error::InvalidValue)?;

        self.i2c
            .write(self.device_addr, &write_buf)
            .await
            .map_err(Bq32002Error::I2c)
    }

    /// Convert BCD to binary
    fn bcd_to_bin(bcd: u8) -> u8 {
        (bcd & 0x0F) + ((bcd >> 4) * 10)
    }

    /// Convert binary to BCD
    fn bin_to_bcd(bin: u8) -> u8 {
        ((bin / 10) << 4) | (bin % 10)
    }

    /// Get device address
    pub fn device_address(&self) -> u8 {
        self.device_addr
    }
}

impl DateTime {
    /// Create a DateTime from a Unix timestamp (seconds since 1970-01-01 00:00:00)
    pub fn from_timestamp(timestamp: u32) -> Self {
        const SECONDS_PER_DAY: u32 = 86400;
        const DAYS_IN_YEAR: u32 = 365;
        const EPOCH_YEAR: u32 = 1970;

        let mut days = timestamp / SECONDS_PER_DAY;
        let seconds_in_day = timestamp % SECONDS_PER_DAY;

        let hours = (seconds_in_day / 3600) as u8;
        let minutes = ((seconds_in_day % 3600) / 60) as u8;
        let seconds = (seconds_in_day % 60) as u8;

        let mut year = EPOCH_YEAR;
        while days >= DAYS_IN_YEAR {
            days -= DAYS_IN_YEAR;
            year += 1;
            if year % 4 == 0 {
                if days > 0 {
                    days -= 1;
                }
            }
        }

        let century = ((year / 100) - 19) as u8;
        let year = (year % 100) as u8;

        const DAYS_PER_MONTH: [u8; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
        let mut month = 1u8;
        for &days_in_month in &DAYS_PER_MONTH {
            if days >= days_in_month as u32 {
                days -= days_in_month as u32;
                month += 1;
            } else {
                break;
            }
        }
        let day = (days + 1) as u8;

        Self {
            year,
            month,
            day,
            weekday: 1,
            hours,
            minutes,
            seconds,
            century,
        }
    }
}
