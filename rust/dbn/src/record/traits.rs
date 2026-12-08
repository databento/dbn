//! Core traits for working with DBN records.
//!
//! - [`Record`]: read-only access to any record's header, size, timestamps, and raw bytes.
//! - [`RecordMut`]: mutable access to the record header.
//! - [`HasRType`]: implemented by concrete record types (e.g. [`MboMsg`](crate::MboMsg)),
//!   associates a static `rtype` used for downcasting via [`RecordRef`](crate::RecordRef).
//! - [`RecordHeaderKind`]: the header layouts a record can begin with, abstracted so
//!   framing and downcasting work on any DBN version.
//! - [`RecordHeaderMut`]: setters for the fields of any record header.

use std::ops::RangeInclusive;

use super::ts_to_dt;
use crate::{Publisher, RType, RecordHeader};

/// Used for polymorphism around types all beginning with a record header where `rtype`
/// is the discriminant used for indicating the type of record. [`Header`](Self::Header)
/// names which header layout, and so which DBN version.
///
/// All record types are plain old data held in sequential memory, and therefore
/// implement `AsRef<[u8]>` for simple serialization to bytes.
///
/// [`RecordRef`](crate::RecordRef) acts similar to a `&dyn Record`.
pub trait Record: AsRef<[u8]> {
    /// The layout of the record header this type begins with. Ties a record to a DBN
    /// version so [`RecordRef`](crate::RecordRef) downcasts can't mix a v1-v3 type with
    /// a v4 header (or vice versa).
    type Header: RecordHeaderKind;

    /// Returns the size of the record in bytes.
    fn record_size(&self) -> usize;

    /// Tries to convert the raw record type into an enum which is useful for exhaustive
    /// pattern matching.
    ///
    /// # Errors
    /// This function returns an error if the `rtype` field does not
    /// contain a valid, known [`RType`].
    fn rtype(&self) -> crate::Result<RType>;

    /// Returns the raw record type.
    fn raw_rtype(&self) -> u16;

    /// Returns the record's publisher ID.
    fn publisher_id(&self) -> u16;

    /// Tries to convert the raw `publisher_id` into an enum which is useful for
    /// exhaustive pattern matching.
    ///
    /// # Errors
    /// This function returns an error if the `publisher_id` does not correspond with
    /// any known [`Publisher`].
    fn publisher(&self) -> crate::Result<Publisher>;

    /// Returns the record's instrument ID.
    fn instrument_id(&self) -> u64;

    /// Returns the raw event timestamp from the record header.
    fn raw_ts_event(&self) -> u64;

    /// Returns the raw primary timestamp for the record.
    ///
    /// This timestamp should be used for sorting records as well as indexing into any
    /// symbology data structure.
    fn raw_index_ts(&self) -> u64 {
        self.raw_ts_event()
    }

    /// Returns the primary timestamp for the record. Returns `None` if the primary
    /// timestamp contains the sentinel value for a null timestamp.
    ///
    /// This timestamp should be used for sorting records as well as indexing into any
    /// symbology data structure.
    fn index_ts(&self) -> Option<time::OffsetDateTime> {
        ts_to_dt(self.raw_index_ts())
    }

    /// Returns the primary date for the record; the date component of the primary
    /// timestamp (`index_ts()`). Returns `None` if the primary timestamp contains the
    /// sentinel value for a null timestamp.
    fn index_date(&self) -> Option<time::Date> {
        self.index_ts().map(|dt| dt.date())
    }
}

/// Used for polymorphism around mutable types beginning with a record header.
pub trait RecordMut: Record {
    /// Returns a mutable reference to the header that comes at the beginning of all
    /// record types.
    fn header_mut(&mut self) -> &mut Self::Header;
}

/// An extension of the [`Record`] trait for types with a static [`RType`]. Used for
/// determining if a rtype matches a type.
///
/// Because of the static function requirement, this trait is implemented by all concrete record
/// types like [`MboMsg`](crate::MboMsg), but not by [`RecordRef`](crate::RecordRef), which can reference a record of
/// dynamic type.
///
/// While not _dyn compatible_, [`RecordRef`](crate::RecordRef) acts like a `&dyn HasRType`.
pub trait HasRType: Record {
    /// Returns `true` if `rtype` matches the value associated with the implementing type.
    fn has_rtype(rtype: u16) -> bool;
}

/// Abstracts over the DBN record header layouts so encoders, decoders, and
/// [`RecordRef`](crate::RecordRef) can frame a record and downcast it without knowing
/// which DBN version it came from.
pub trait RecordHeaderKind: private::Sealed + Copy + std::fmt::Debug + 'static {
    /// The integer type of the header's `rtype`.
    type RType: Copy + Into<u16>;
    /// The integer type of the header's `instrument_id`.
    type InstrumentId: Copy + Into<u64>;

    /// The width of the header in bytes.
    const HEADER_LEN: usize = size_of::<Self>();

    /// The DBN versions whose records begin with this header.
    const DBN_VERSIONS: RangeInclusive<u8>;

    /// Reads the size of the whole record at the start of `data` from its header's
    /// `length`. `data` must hold at least [`HEADER_LEN`](Self::HEADER_LEN) bytes.
    ///
    /// # Errors
    /// This function returns an error if the length can't describe a record.
    fn frame_len(data: &[u8]) -> crate::Result<usize>;

    /// Returns the size of the whole record in bytes, derived from the header's `length`.
    fn record_size(&self) -> usize;

    /// Returns the raw record type.
    fn raw_rtype(&self) -> u16;
}

/// Mutable access to the fields of a record header.
pub trait RecordHeaderMut: RecordHeaderKind {
    /// Sets the record type.
    fn set_rtype(&mut self, rtype: Self::RType);

    /// Sets the publisher ID.
    fn set_publisher_id(&mut self, publisher_id: u16);

    /// Sets the instrument ID.
    fn set_instrument_id(&mut self, instrument_id: Self::InstrumentId);

    /// Sets the matching-engine-received timestamp.
    fn set_ts_event(&mut self, ts_event: u64);

    /// Sets `length` so the header describes a record of `size` bytes.
    ///
    /// # Safety
    /// At least `size` bytes must follow the start of this header, because readers trust
    /// it to frame and downcast the record.
    ///
    /// # Panics
    /// This function panics if `length` can't represent `size`.
    unsafe fn set_record_size(&mut self, size: usize);
}

impl RecordHeaderKind for RecordHeader {
    type RType = u8;
    type InstrumentId = u32;

    const DBN_VERSIONS: RangeInclusive<u8> = 1..=3;

    #[inline(always)]
    fn frame_len(data: &[u8]) -> crate::Result<usize> {
        let length = data[0] as usize * RecordHeader::LENGTH_MULTIPLIER;
        if length < Self::HEADER_LEN {
            return Err(impossible_length(length));
        }
        Ok(length)
    }

    fn record_size(&self) -> usize {
        RecordHeader::record_size(self)
    }

    fn raw_rtype(&self) -> u16 {
        self.rtype as u16
    }
}

impl RecordHeaderKind for crate::v4::RecordHeader {
    type RType = u16;
    type InstrumentId = u64;

    const DBN_VERSIONS: RangeInclusive<u8> = 4..=4;

    #[inline]
    fn frame_len(data: &[u8]) -> crate::Result<usize> {
        use crate::v4::framing::{self, is_framing_rtype};

        let rtype = u16::from_le_bytes([data[2], data[3]]);
        let length = if is_framing_rtype(rtype) {
            framing::frame_len(data)?
        } else {
            Self::HEADER_LEN + usize::from(u16::from_le_bytes([data[0], data[1]]))
        };
        if !length.is_multiple_of(8) {
            return Err(unaligned_length(length));
        }
        Ok(length)
    }

    fn record_size(&self) -> usize {
        crate::v4::RecordHeader::record_size(self)
    }

    fn raw_rtype(&self) -> u16 {
        self.rtype
    }
}

#[cold]
#[inline(never)]
fn impossible_length(length: usize) -> crate::Error {
    crate::Error::decode(format!(
        "invalid record with impossible length {length} which is shorter than the header"
    ))
}

#[cold]
#[inline(never)]
fn unaligned_length(length: usize) -> crate::Error {
    crate::Error::decode(format!(
        "invalid record with length {length} which is not a multiple of 8"
    ))
}

impl RecordHeaderMut for RecordHeader {
    fn set_rtype(&mut self, rtype: u8) {
        self.rtype = rtype;
    }

    fn set_publisher_id(&mut self, publisher_id: u16) {
        self.publisher_id = publisher_id;
    }

    fn set_instrument_id(&mut self, instrument_id: u32) {
        self.instrument_id = instrument_id;
    }

    fn set_ts_event(&mut self, ts_event: u64) {
        self.ts_event = ts_event;
    }

    unsafe fn set_record_size(&mut self, size: usize) {
        assert!(
            size >= Self::HEADER_LEN && size.is_multiple_of(RecordHeader::LENGTH_MULTIPLIER),
            "record size {size} isn't a multiple of {} at least the header size",
            RecordHeader::LENGTH_MULTIPLIER
        );
        self.length = u8::try_from(size / RecordHeader::LENGTH_MULTIPLIER)
            .unwrap_or_else(|_| panic!("record size {size} overflows `length`"));
    }
}

impl RecordHeaderMut for crate::v4::RecordHeader {
    fn set_rtype(&mut self, rtype: u16) {
        self.rtype = rtype;
    }

    fn set_publisher_id(&mut self, publisher_id: u16) {
        self.publisher_id = publisher_id;
    }

    fn set_instrument_id(&mut self, instrument_id: u64) {
        self.instrument_id = instrument_id;
    }

    fn set_ts_event(&mut self, ts_event: u64) {
        self.ts_event = ts_event;
    }

    unsafe fn set_record_size(&mut self, size: usize) {
        let body = size
            .checked_sub(Self::HEADER_LEN)
            .unwrap_or_else(|| panic!("record size {size} is shorter than the header"));
        self.length =
            u16::try_from(body).unwrap_or_else(|_| panic!("record size {size} overflows `length`"));
    }
}

mod private {
    use super::RecordHeaderMut;

    pub trait Sealed {
        /// # Safety
        /// See [`RecordHeaderMut::set_record_size()`].
        unsafe fn rewrite_record_size(&mut self, size: usize);
    }

    impl Sealed for super::RecordHeader {
        unsafe fn rewrite_record_size(&mut self, size: usize) {
            // SAFETY: same contract
            unsafe { self.set_record_size(size) }
        }
    }

    impl Sealed for crate::v4::RecordHeader {
        unsafe fn rewrite_record_size(&mut self, size: usize) {
            // SAFETY: same contract
            unsafe { self.set_record_size(size) }
        }
    }
}
