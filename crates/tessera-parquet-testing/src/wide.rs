//! Files of one group of wide values, for the tool that reads the memory
//! of scans: written a few values at a time, so that the writer holds a
//! page and a dictionary, not the file.

use std::fs::File;
use std::path::Path;
use std::sync::Arc;

use parquet::basic::Encoding;
use parquet::data_type::{ByteArray, ByteArrayType};
use parquet::errors::{ParquetError, Result};
use parquet::file::properties::WriterProperties;
use parquet::file::writer::SerializedFileWriter;
use parquet::schema::parser::parse_message_type;

/// How the values of a wide file are stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    /// Each value whole.
    Plain,
    /// In `DELTA_BYTE_ARRAY`: each value without the start it shares with
    /// the one before.
    Delta,
    /// Through a dictionary of `distinct` values, the page that holds
    /// them of at most `page_bytes`, past which the writer leaves the
    /// dictionary.
    Dictionary {
        /// The distinct values.
        distinct: usize,
        /// The limit of the dictionary's page.
        page_bytes: usize,
    },
}

/// A file of one group of one required column of bytes, `b`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wide {
    /// The rows of the group.
    pub rows: usize,
    /// The bytes of each value, 8 at least.
    pub width: usize,
    /// How the values are stored.
    pub form: Form,
    /// The values the writer takes at a time, and the most that a page of
    /// data holds.
    pub batch: usize,
}

impl Wide {
    /// The value of the row `row`: bytes of one letter about the row's
    /// number, or of its distinct value's, in the middle, so that two
    /// values share their first half.
    pub fn value(&self, row: usize) -> Vec<u8> {
        let number = match self.form {
            Form::Dictionary { distinct, .. } => row % distinct,
            Form::Plain | Form::Delta => row,
        };
        let mut value = vec![b'w'; self.width];
        let middle = self.width / 2 - 4;
        value[middle..middle + 8].copy_from_slice(format!("{number:08}").as_bytes());
        value
    }

    /// Writes the file at `path`.
    ///
    /// # Errors
    ///
    /// The writer's own, a file that cannot be written among them.
    ///
    /// # Panics
    ///
    /// For values of fewer than 8 bytes, a batch of no row, a dictionary
    /// of no value, and a row's number of more than eight digits.
    pub fn write(&self, path: &Path) -> Result<()> {
        let schema = parse_message_type("message wide { required binary b; }")?;
        let properties = WriterProperties::builder()
            .set_max_row_group_row_count(None)
            .set_write_batch_size(self.batch)
            .set_data_page_row_count_limit(self.batch)
            // The rows alone close a page.
            .set_data_page_size_limit(usize::MAX);
        let properties = match self.form {
            Form::Plain => properties
                .set_dictionary_enabled(false)
                .set_encoding(Encoding::PLAIN),
            Form::Delta => properties
                .set_dictionary_enabled(false)
                .set_encoding(Encoding::DELTA_BYTE_ARRAY),
            Form::Dictionary { page_bytes, .. } => {
                properties.set_dictionary_page_size_limit(page_bytes)
            }
        };
        let mut writer = SerializedFileWriter::new(
            File::create(path)?,
            Arc::new(schema),
            Arc::new(properties.build()),
        )?;
        let mut group = writer.next_row_group()?;
        let mut column = group
            .next_column()?
            .ok_or_else(|| ParquetError::General(String::from("a schema of no column")))?;
        for start in (0..self.rows).step_by(self.batch) {
            let rows = start..self.rows.min(start + self.batch);
            let values: Vec<_> = rows.map(|row| ByteArray::from(self.value(row))).collect();
            column
                .typed::<ByteArrayType>()
                .write_batch(&values, None, None)?;
        }
        column.close()?;
        group.close()?;
        writer.close()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use parquet::column::page::Page;
    use parquet::column::reader::ColumnReader;
    use parquet::file::reader::{FileReader, SerializedFileReader};

    /// The pages of data of the file's one chunk, each its encoding and
    /// its values, and the values of its dictionary; every value read back
    /// being the row's.
    fn written(wide: Wide) -> (Vec<(Encoding, u32)>, Option<u32>) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("wide.parquet");
        wide.write(&path).unwrap();
        let file = SerializedFileReader::new(File::open(&path).unwrap()).unwrap();
        assert_eq!(file.num_row_groups(), 1);
        let group = file.get_row_group(0).unwrap();
        let (mut data, mut dictionary) = (Vec::new(), None);
        for page in group.get_column_page_reader(0).unwrap() {
            match page.unwrap() {
                Page::DictionaryPage { num_values, .. } => dictionary = Some(num_values),
                page => data.push((page.encoding(), page.num_values())),
            }
        }
        let ColumnReader::ByteArrayColumnReader(mut reader) = group.get_column_reader(0).unwrap()
        else {
            panic!("a column of another type");
        };
        let mut values = Vec::new();
        while values.len() < wide.rows {
            let (_, read, _) = reader
                .read_records(wide.rows - values.len(), None, None, &mut values)
                .unwrap();
            assert!(read > 0);
        }
        for (row, value) in values.iter().enumerate() {
            assert_eq!(value.data(), wide.value(row));
        }
        (data, dictionary)
    }

    /// A page of data holds a batch of values, the last one the rest.
    #[test]
    fn a_page_of_a_batch_in_each_form() {
        let of = |form| Wide {
            rows: 20,
            width: 1 << 20,
            form,
            batch: 8,
        };
        for (form, encoding) in [
            (Form::Plain, Encoding::PLAIN),
            (Form::Delta, Encoding::DELTA_BYTE_ARRAY),
        ] {
            let pages = vec![(encoding, 8), (encoding, 8), (encoding, 4)];
            assert_eq!(written(of(form)), (pages, None));
        }
    }

    #[test]
    fn one_batch_makes_one_page() {
        let wide = Wide {
            rows: 20,
            width: 1 << 20,
            form: Form::Plain,
            batch: 20,
        };
        assert_eq!(written(wide), (vec![(Encoding::PLAIN, 20)], None));
    }

    /// A dictionary within its page's limit holds every value, and one past
    /// it leaves the later rows plain.
    #[test]
    fn a_dictionary_within_its_limit() {
        let of = |page_bytes| Wide {
            rows: 40,
            width: 1000,
            form: Form::Dictionary {
                distinct: 20,
                page_bytes,
            },
            batch: 8,
        };
        let (data, dictionary) = written(of(30_000));
        assert_eq!(dictionary, Some(20));
        assert_eq!(data, vec![(Encoding::RLE_DICTIONARY, 8); 5]);
        let (data, dictionary) = written(of(10_000));
        assert!(dictionary < Some(20));
        assert_eq!(data.last().unwrap().0, Encoding::PLAIN);
    }
}
