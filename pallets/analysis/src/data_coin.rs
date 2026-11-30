use frame_support::pallet_prelude::*;
use frame_support::traits::ReservableCurrency;
use sp_std::vec::Vec;

use crate::pallet::*;
use crate::DATA_COIN_LOCK;
use crate::ColumnDef;
use crate::DataMode;
use crate::DataSource;
use crate::DataValue;
use crate::DataType;
use crate::Category;
use crate::Frequency;
use crate::Geography;

impl<T: Config> Pallet<T> {
    pub fn do_mint_data_coin(
        who: T::AccountId,
        schema: Vec<ColumnDef>,
        mode: DataMode,
        source: Option<DataSource>,
        tags: Vec<Vec<u8>>,
        category: Category,
        frequency: Frequency,
        geography: Geography,
        initial_rows: Vec<Vec<DataValue>>,
    ) -> DispatchResult {
        let schema_len = schema.len() as u32;
        ensure!(schema_len > 0, Error::<T>::SchemaMismatch);
        ensure!(
            schema_len <= T::MaxColumns::get(),
            Error::<T>::MaxColumnsReached
        );

        T::Currency::reserve(&who, DATA_COIN_LOCK)
            .map_err(|_| Error::<T>::InsufficientFunds)?;

        let coin_id = NextDataCoinId::<T>::get();
        let next_id = coin_id.checked_add(1).ok_or(Error::<T>::MaxEntitiesReached)?;
        NextDataCoinId::<T>::put(next_id);

        let current_block = frame_system::Pallet::<T>::block_number();

        let info = DataCoinInfoOf {
            creator: who.clone(),
            schema: schema.clone(),
            mode: mode.clone(),
            source,
            tags,
            category,
            frequency,
            geography,
            rows: 0,
            created_at: current_block,
            last_updated: current_block,
            active: true,
        };
        DataCoins::<T>::insert(coin_id, info);

        if !initial_rows.is_empty() {
            for row in &initial_rows {
                validate_row_against_schema::<T>(&schema, row)?;
            }
            for (col_idx, _col_def) in schema.iter().enumerate() {
                let col_values: Vec<DataValue> = initial_rows.iter()
                    .map(|row| row[col_idx].clone())
                    .collect();
                Columns::<T>::insert((coin_id, col_idx as u16, 0), col_values);
                ColumnChunkCount::<T>::insert(coin_id, col_idx as u16, 1);
            }
            DataCoins::<T>::mutate(coin_id, |opt| {
                if let Some(info) = opt {
                    info.rows = initial_rows.len() as u32;
                }
            });
        }

        Self::deposit_event(Event::DataCoinCreated {
            coin_id,
            creator: who,
            columns: schema_len as u16,
        });

        Ok(())
    }

    pub fn do_append_rows(
        who: T::AccountId,
        coin_id: u32,
        rows: Vec<Vec<DataValue>>,
    ) -> DispatchResult {
        let mut info = DataCoins::<T>::get(coin_id)
            .ok_or(Error::<T>::DataCoinNotFound)?;
        ensure!(info.active, Error::<T>::DataCoinNotActive);
        ensure!(info.creator == who, Error::<T>::NotDataCoinCreator);
        ensure!(info.mode == DataMode::AppendOnly, Error::<T>::NotAppendOnly);

        let existing_rows = info.rows;
        let new_row_count = rows.len() as u32;

        for row in &rows {
            validate_row_against_schema::<T>(&info.schema, row)?;
        }

        let chunk_size: u32 = 1024;
        for (col_idx, _col_def) in info.schema.iter().enumerate() {
            let col_idx = col_idx as u16;
            let existing_chunks = ColumnChunkCount::<T>::get(coin_id, col_idx);
            let last_chunk_idx = if existing_chunks > 0 { existing_chunks - 1 } else { 0 };
            let current_chunk_len = if existing_chunks > 0 {
                Columns::<T>::get((coin_id, col_idx, last_chunk_idx))
                    .map(|c| c.len() as u32)
                    .unwrap_or(0)
            } else {
                0
            };

            let new_values: Vec<DataValue> = rows.iter().map(|row| row[col_idx as usize].clone()).collect();

            let mut chunk_idx = last_chunk_idx;
            let mut remaining = new_values.as_slice();
            let mut offset = current_chunk_len;

            while !remaining.is_empty() {
                let space = chunk_size.saturating_sub(offset);
                let take = (space as usize).min(remaining.len());
                let mut chunk = Columns::<T>::get((coin_id, col_idx, chunk_idx)).unwrap_or_default();

                chunk.extend_from_slice(&remaining[..take]);
                Columns::<T>::insert((coin_id, col_idx, chunk_idx), chunk);

                remaining = &remaining[take..];
                offset = 0;
                chunk_idx += 1;
            }

            ColumnChunkCount::<T>::insert(coin_id, col_idx, chunk_idx);
        }

        info.rows = existing_rows + new_row_count;
        info.last_updated = frame_system::Pallet::<T>::block_number();
        DataCoins::<T>::insert(coin_id, info);

        Self::deposit_event(Event::DataCoinAppended {
            coin_id,
            new_rows: new_row_count,
        });

        Ok(())
    }

    pub fn do_update_cell(
        who: T::AccountId,
        coin_id: u32,
        col_idx: u16,
        row_idx: u32,
        value: DataValue,
    ) -> DispatchResult {
        let info = DataCoins::<T>::get(coin_id)
            .ok_or(Error::<T>::DataCoinNotFound)?;
        ensure!(info.active, Error::<T>::DataCoinNotActive);
        ensure!(info.creator == who, Error::<T>::NotDataCoinCreator);
        ensure!((col_idx as usize) < info.schema.len(), Error::<T>::SchemaMismatch);

        let col_def = &info.schema[col_idx as usize];
        type_checks_out::<T>(col_def, &value)?;
        ensure!(row_idx < info.rows, Error::<T>::DataCoinNotFound);

        let chunk_idx = row_idx / 1024;
        let offset = (row_idx % 1024) as usize;
        let mut chunk = Columns::<T>::get((coin_id, col_idx, chunk_idx))
            .ok_or(Error::<T>::DataCoinNotFound)?;
        if offset >= chunk.len() {
            return Err(Error::<T>::DataCoinNotFound.into());
        }
        chunk[offset] = value.clone();
        Columns::<T>::insert((coin_id, col_idx, chunk_idx), chunk);

        Self::deposit_event(Event::DataCoinCellUpdated {
            coin_id,
            col_idx,
            row_idx,
        });

        Ok(())
    }

    pub fn do_deactivate_data_coin(
        who: T::AccountId,
        coin_id: u32,
    ) -> DispatchResult {
        let mut info = DataCoins::<T>::get(coin_id)
            .ok_or(Error::<T>::DataCoinNotFound)?;
        ensure!(info.creator == who, Error::<T>::NotDataCoinCreator);
        ensure!(info.active, Error::<T>::DataCoinNotActive);

        info.active = false;
        DataCoins::<T>::insert(coin_id, info);

        T::Currency::unreserve(&who, DATA_COIN_LOCK);

        Self::deposit_event(Event::DataCoinDeactivated { coin_id });

        Ok(())
    }
}

fn validate_row_against_schema<T: Config>(
    schema: &[ColumnDef],
    row: &[DataValue],
) -> DispatchResult {
    if row.len() != schema.len() {
        return Err(Error::<T>::SchemaMismatch.into());
    }
    for (i, col_def) in schema.iter().enumerate() {
        type_checks_out::<T>(col_def, &row[i])?;
    }
    Ok(())
}

fn type_checks_out<T: Config>(col_def: &ColumnDef, val: &DataValue) -> DispatchResult {
    let ok = matches!(
        (val, &col_def.data_type),
        (DataValue::Float(_, _), DataType::Float(_))
            | (DataValue::Int(_), DataType::Int)
            | (DataValue::Text(_), DataType::Text)
            | (DataValue::TimeStamp(_), DataType::TimeStamp)
            | (DataValue::Bool(_), DataType::Bool)
    );
    ensure!(ok, Error::<T>::SchemaMismatch);
    Ok(())
}

pub fn evaluate_derived_coin<T: Config>(coin_id: u32, interval_blocks: u32) -> Result<(), &'static str> {
    let coin = DataCoins::<T>::get(coin_id)
        .ok_or(Error::<T>::DataCoinNotFound)?;
    if !coin.active { return Ok(()); }

    let expr = match &coin.mode {
        DataMode::Derived(expr) => expr.clone(),
        _ => return Ok(()),
    };

    let current_block = frame_system::Pallet::<T>::block_number();
    let block_num: u64 = TryInto::<u64>::try_into(current_block).unwrap_or(0);
    if coin.rows > 0 && block_num - TryInto::<u64>::try_into(coin.last_updated).unwrap_or(0) < interval_blocks as u64 {
        return Ok(());
    }

    let query_result = crate::sql::execute_query::<T>(&expr)?;
    if query_result.len() < 8 { return Ok(()); }

    let new_row_count = u32::from_le_bytes(query_result[0..4].try_into().unwrap_or([0;4]));
    let col_count = u32::from_le_bytes(query_result[4..8].try_into().unwrap_or([0;4]));

    if new_row_count == 0 || col_count == 0 { return Ok(()); }

    let mut offset: usize = 8;
    let mut new_columns: Vec<Vec<DataValue>> = Vec::with_capacity(col_count as usize);
    for _ in 0..col_count as usize { new_columns.push(Vec::with_capacity(new_row_count as usize)); }

    for _ in 0..new_row_count as usize {
        for col in 0..col_count as usize {
            if offset >= query_result.len() { return Ok(()); }
            match query_result[offset] {
                0 => {
                    if offset + 9 >= query_result.len() { return Err("truncated"); }
                    let mantissa = i64::from_le_bytes(query_result[offset+1..offset+9].try_into().unwrap_or([0;8]));
                    let decimals = query_result[offset+9];
                    new_columns[col].push(DataValue::Float(mantissa, decimals));
                    offset += 10;
                }
                1 => {
                    if offset + 9 >= query_result.len() { return Err("truncated"); }
                    let v = i64::from_le_bytes(query_result[offset+1..offset+9].try_into().unwrap_or([0;8]));
                    new_columns[col].push(DataValue::Int(v));
                    offset += 9;
                }
                2 => {
                    if offset + 5 >= query_result.len() { return Err("truncated"); }
                    let len = u32::from_le_bytes(query_result[offset+1..offset+5].try_into().unwrap_or([0;4]));
                    let end = offset + 5 + len as usize;
                    if end > query_result.len() { return Err("truncated"); }
                    new_columns[col].push(DataValue::Text(query_result[offset+5..end].to_vec()));
                    offset = end;
                }
                3 => {
                    if offset + 9 >= query_result.len() { return Err("truncated"); }
                    let v = u64::from_le_bytes(query_result[offset+1..offset+9].try_into().unwrap_or([0;8]));
                    new_columns[col].push(DataValue::TimeStamp(v));
                    offset += 9;
                }
                4 => {
                    new_columns[col].push(DataValue::Bool(query_result.get(offset+1).copied().unwrap_or(0) != 0));
                    offset += 2;
                }
                5 => {
                    new_columns[col].push(DataValue::Null);
                    offset += 1;
                }
                _ => return Err("unknown value type"),
            }
        }
    }

    let chunk_size: u32 = 1024;
    for (col_idx, col_data) in new_columns.iter().enumerate() {
        let col_idx = col_idx as u16;
        let mut chunk_idx = 0u32;
        let mut remaining = col_data.as_slice();
        while !remaining.is_empty() {
            let take = (chunk_size as usize).min(remaining.len());
            Columns::<T>::insert((coin_id, col_idx, chunk_idx), remaining[..take].to_vec());
            remaining = &remaining[take..];
            chunk_idx += 1;
        }
        ColumnChunkCount::<T>::insert(coin_id, col_idx, chunk_idx);
    }

    DataCoins::<T>::mutate(coin_id, |opt| {
        if let Some(info) = opt {
            info.rows = new_row_count;
            info.last_updated = current_block;
        }
    });

    Ok(())
}
