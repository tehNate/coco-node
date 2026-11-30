use crate::pallet::*;
use crate::ColumnDef;
use crate::DataValue;
use crate::DataType;
use sp_std::vec::Vec;

pub fn execute_query<T: Config>(query: &[u8]) -> Result<Vec<u8>, &'static str> {
    let q = core::str::from_utf8(query).map_err(|_| "invalid utf8")?;
    let coin_id = parse_coin_ref(q)?;

    let info = DataCoins::<T>::get(coin_id).ok_or("DataCoin not found")?;
    if !info.active { return Err("DataCoin inactive"); }

    let parsed = parse_select(q, &info.schema)?;
    let row_count = info.rows as usize;
    if row_count == 0 { return Ok(Vec::new()); }

    let mut rows: Vec<Vec<DataValue>> = Vec::with_capacity(row_count);
    for row_idx in 0..row_count {
        let mut row = Vec::with_capacity(parsed.col_indices.len());
        for &col_idx in &parsed.col_indices {
            let chunk_idx = row_idx as u32 / 1024;
            let offset = row_idx as u32 % 1024;
            let chunk = Columns::<T>::get((coin_id, col_idx, chunk_idx))
                .ok_or("column data missing")?;
            if (offset as usize) >= chunk.len() { return Err("row out of range"); }
            row.push(chunk[offset as usize].clone());
        }
        rows.push(row);
    }

    if let Some(ref filter) = parsed.where_clause {
        rows.retain(|row| evaluate_where(row, &parsed.col_indices, &info.schema, filter));
    }

    if let Some(ref order) = parsed.order_by {
        let oi = order.col_idx;
        let asc = order.ascending;
        let ocol = parsed.col_indices.iter().position(|&c| c == oi).ok_or("order column not selected")?;
        rows.sort_by(|a, b| {
            let cmp = compare_values(&a[ocol], &b[ocol]);
            if asc { cmp } else { cmp.reverse() }
        });
    }

    if parsed.limit > 0 && (parsed.limit as usize) < rows.len() {
        rows.truncate(parsed.limit as usize);
    }

    if let Some(ref group) = parsed.group_by {
        let gcol = parsed.col_indices.iter().position(|&c| c == group.col_idx).ok_or("group column not selected")?;
        rows = aggregate_rows(&rows, gcol, &parsed.aggregates, &parsed.col_indices);
    }

    Ok(flatten_rows(&rows))
}

struct ParsedQuery {
    col_indices: Vec<u16>,
    where_clause: Option<WhereClause>,
    group_by: Option<GroupBy>,
    order_by: Option<OrderBy>,
    limit: u32,
    aggregates: Vec<(usize, AggFn)>,
}

struct WhereClause {
    conditions: Vec<Condition>,
}

struct Condition {
    col_name: Vec<u8>,
    op: CmpOp,
    value: DataValue,
}

enum CmpOp { Eq, Neq, Lt, Gt, Lte, Gte, Like }

struct GroupBy {
    col_idx: u16,
}

struct OrderBy {
    col_idx: u16,
    ascending: bool,
}

enum AggFn { Sum, Avg, Count, Max, Min }

fn parse_select(query: &str, schema: &[ColumnDef]) -> Result<ParsedQuery, &'static str> {
    let select_pos = query.find("SELECT ").or_else(|| query.find("select ")).ok_or("missing SELECT")?;
    let from_pos = query[select_pos..].find(" FROM ").or_else(|| query[select_pos..].find(" from ")).ok_or("missing FROM")?;
    let cols_str = &query[select_pos + 7..select_pos + from_pos];

    let mut col_indices = Vec::new();
    let mut aggregates = Vec::new();

    for part in cols_str.split(',').map(|s| s.trim()).filter(|s| !s.is_empty()) {
        if part == "*" {
            for i in 0..schema.len() { col_indices.push(i as u16); }
            continue;
        }

        let (fn_name, inner) = extract_agg(part);
        if let Some(fn_name) = fn_name {
            let col_name = inner;
            if col_name == "*" && fn_name == "COUNT" {
                aggregates.push((col_indices.len(), AggFn::Count));
                col_indices.push(0);
                continue;
            }
            let idx = find_column(schema, col_name)?;
            col_indices.push(idx);
            let agg_fn = match fn_name {
                "SUM" => AggFn::Sum, "AVG" => AggFn::Avg, "COUNT" => AggFn::Count,
                "MAX" => AggFn::Max, "MIN" => AggFn::Min, _ => return Err("unknown agg"),
            };
            aggregates.push((col_indices.len() - 1, agg_fn));
        } else {
            let idx = find_column(schema, part)?;
            col_indices.push(idx);
        }
    }

    let rest = &query[select_pos + from_pos + 6..];

    let where_clause = parse_where(rest, schema);
    let group_by = parse_group_by(rest, schema);
    let order_by_val = parse_order_by(rest, schema);
    let limit = parse_limit(rest);

    Ok(ParsedQuery {
        col_indices,
        where_clause,
        group_by,
        order_by: order_by_val,
        limit,
        aggregates,
    })
}

fn extract_agg(col_str: &str) -> (Option<&str>, &str) {
    let s = col_str.trim();
    for fn_name in &["SUM", "AVG", "COUNT", "MAX", "MIN"] {
        let fn_len = fn_name.len();
        let up: Vec<u8> = col_str.as_bytes().iter().take(fn_len).map(|b| b.to_ascii_uppercase()).collect();
        if up.len() == fn_len && up == fn_name.as_bytes() && s.contains('(') {
            let inner_start = s.find('(').unwrap() + 1;
            let inner_end = s.rfind(')').unwrap_or(s.len());
            if inner_end > inner_start {
                return (Some(fn_name), s[inner_start..inner_end].trim());
            }
        }
    }
    (None, s)
}

fn parse_where(rest: &str, schema: &[ColumnDef]) -> Option<WhereClause> {
    let pos = rest.find("WHERE ").or_else(|| rest.find("where "))?;
    let clause_str = &rest[pos + 6..];
    let end = find_clause_end(clause_str);
    let clause = &clause_str[..end];

    let mut conditions = Vec::new();
    let parts = split_on_and_or(clause);
    for part in parts {
        if let Some(cond) = parse_condition(part.trim(), schema) {
            conditions.push(cond);
        }
    }
    if conditions.is_empty() { None } else { Some(WhereClause { conditions }) }
}

fn find_clause_end(s: &str) -> usize {
    for keyword in &["ORDER BY", "order by", "GROUP BY", "group by", "LIMIT", "limit", "JOIN", "join"] {
        if let Some(pos) = s.find(keyword) { return pos; }
    }
    s.len()
}

fn bytes_eq_ignore_case(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() { return false; }
    a.iter().zip(b.iter()).all(|(x, y)| x.to_ascii_uppercase() == y.to_ascii_uppercase())
}

fn str_eq_ignore_case(a: &str, b: &str) -> bool {
    bytes_eq_ignore_case(a.as_bytes(), b.as_bytes())
}

fn split_on_and_or(s: &str) -> Vec<&str> {
    let mut result = Vec::new();
    let bytes = s.as_bytes();
    let mut start = 0;
    let mut i = 0;
    while i < bytes.len() {
        let remaining = &bytes[i..];
        let is_and = remaining.len() >= 5 && bytes_eq_ignore_case(&remaining[..5], b" AND ");
        let is_or = remaining.len() >= 4 && bytes_eq_ignore_case(&remaining[..4], b" OR ");
        let sep_len = if is_and { 5 } else if is_or { 4 } else { 0 };
        if sep_len > 0 {
            result.push(core::str::from_utf8(&bytes[start..i]).unwrap_or(""));
            i += sep_len;
            start = i;
        } else {
            i += 1;
        }
    }
    if start < bytes.len() {
        result.push(core::str::from_utf8(&bytes[start..]).unwrap_or(""));
    }
    result
}

fn parse_condition(s: &str, schema: &[ColumnDef]) -> Option<Condition> {
    let mut col: Vec<u8> = Vec::new(); let mut op_str: Vec<u8> = Vec::new(); let mut val_str: Vec<u8> = Vec::new();
    let mut state = 0u8;

    for ch in s.chars() {
        match state {
            0 => if ch == ' ' || ch == '=' || ch == '<' || ch == '>' || ch == '!' { state = 1; op_str.push(ch as u8); } else { col.push(ch as u8); },
            1 => {
                if ch == '=' || ch == '<' || ch == '>' || ch == '!' { op_str.push(ch as u8); }
                else if ch == '\'' || ch == '"' || ch.is_alphanumeric() || ch == '-' || ch == '.' { state = 2; val_str.push(ch as u8); }
                else if ch != ' ' { val_str.push(ch as u8); state = 2; }
            },
            2 => val_str.push(ch as u8),
            _ => {},
        }
    }

    let op_str = core::str::from_utf8(&op_str).unwrap_or("");
    let op = match op_str.trim() {
        "=" => CmpOp::Eq, "==" => CmpOp::Eq, "!=" => CmpOp::Neq, "<>" => CmpOp::Neq,
        "<" => CmpOp::Lt, ">" => CmpOp::Gt, "<=" => CmpOp::Lte, ">=" => CmpOp::Gte,
        "LIKE" | "like" => CmpOp::Like, _ => return None,
    };

    let val_str_trimmed: Vec<u8> = val_str.iter().filter(|&&b| b != b'\'' && b != b'"' && b != b' ').copied().collect();
    let val_str_slice = core::str::from_utf8(&val_str_trimmed).unwrap_or("");
    let col_name = col;

    let col_trim = core::str::from_utf8(&col_name).unwrap_or("");
    let col_type = schema.iter().find(|c| {
        core::str::from_utf8(&c.name).unwrap_or("") == col_trim
    }).map(|c| c.data_type.clone());

    let value = match col_type {
        Some(DataType::Float(dp)) => {
            let fv: f64 = val_str_slice.parse().unwrap_or(0.0);
            let mut denom: f64 = 1.0;
            for _ in 0..dp { denom *= 10.0; }
            DataValue::Float((fv * denom) as i64, dp)
        }
        Some(DataType::Int) => DataValue::Int(val_str_slice.parse().unwrap_or(0)),
        Some(DataType::Bool) => DataValue::Bool(str_eq_ignore_case(val_str_slice, "true") || val_str_slice == "1"),
        Some(DataType::TimeStamp) => DataValue::TimeStamp(val_str_slice.parse().unwrap_or(0)),
        _ => DataValue::Text(val_str_slice.as_bytes().to_vec()),
    };

    Some(Condition { col_name, op, value })
}

fn evaluate_where(row: &[DataValue], col_indices: &[u16], schema: &[ColumnDef], filter: &WhereClause) -> bool {
    let mut overall = true;
    for (ci, cond) in filter.conditions.iter().enumerate() {
        let col_pos = col_indices.iter().position(|&c| {
            if let Some(cd) = schema.get(c as usize) {
                cd.name == cond.col_name
            } else { false }
        }).unwrap_or(usize::MAX);

        if col_pos == usize::MAX { return false; }

        let val = &row[col_pos];
        let cond_met = match cond.op {
            CmpOp::Eq => val == &cond.value,
            CmpOp::Neq => val != &cond.value,
            CmpOp::Lt => compare_values(val, &cond.value).is_lt(),
            CmpOp::Gt => compare_values(val, &cond.value).is_gt(),
            CmpOp::Lte => !compare_values(val, &cond.value).is_gt(),
            CmpOp::Gte => !compare_values(val, &cond.value).is_lt(),
            CmpOp::Like => text_contains(val, &cond.value),
        };
        if ci == 0 { overall = cond_met; } else { overall = overall && cond_met; }
    }
    overall
}

fn compare_values(a: &DataValue, b: &DataValue) -> core::cmp::Ordering {
    let af = value_to_f64(a);
    let bf = value_to_f64(b);
    if af < bf { core::cmp::Ordering::Less }
    else if af > bf { core::cmp::Ordering::Greater }
    else { core::cmp::Ordering::Equal }
}

fn value_to_f64(v: &DataValue) -> f64 {
    match v {
        DataValue::Float(m, d) => {
            let val = *m as f64;
            let dp = *d as u32;
            let mut denom: f64 = 1.0;
            for _ in 0..dp { denom *= 10.0; }
            val / denom
        }
        DataValue::Int(i) => *i as f64,
        DataValue::TimeStamp(t) => *t as f64,
        DataValue::Bool(b) => if *b { 1.0 } else { 0.0 },
        DataValue::Null => 0.0,
        DataValue::Text(_) => 0.0,
    }
}

fn text_contains(text_val: &DataValue, pattern: &DataValue) -> bool {
    match (text_val, pattern) {
        (DataValue::Text(t), DataValue::Text(p)) => {
            t.windows(p.len()).any(|w| w == p.as_slice())
        }
        _ => false,
    }
}

fn parse_group_by(rest: &str, schema: &[ColumnDef]) -> Option<GroupBy> {
    let pos = rest.find("GROUP BY ").or_else(|| rest.find("group by "))?;
    let g_str = &rest[pos + 9..];
    let end = g_str.find(|c: char| c == ' ' && !g_str.get(..g_str.find(c).unwrap_or(0)).unwrap_or("").contains('O')).unwrap_or(g_str.len());
    let col_name = g_str[..end].trim();
    if col_name.is_empty() { return None; }
    let idx = find_column(schema, col_name).ok()?;
    Some(GroupBy { col_idx: idx })
}

fn parse_order_by(rest: &str, schema: &[ColumnDef]) -> Option<OrderBy> {
    let pos = rest.find("ORDER BY ").or_else(|| rest.find("order by "))?;
    let o_str = &rest[pos + 9..];
    let end = find_clause_end(o_str);
    let clause = o_str[..end].trim();
    let parts: Vec<&str> = clause.split_whitespace().collect();
    if parts.is_empty() { return None; }
    let idx = find_column(schema, parts[0]).ok()?;
    let asc = !parts.get(1).map(|s| str_eq_ignore_case(s, "DESC")).unwrap_or(false);
    Some(OrderBy { col_idx: idx, ascending: asc })
}

fn parse_limit(rest: &str) -> u32 {
    let pos = match rest.find("LIMIT ").or_else(|| rest.find("limit ")) { Some(p) => p, None => return 0 };
    let l_str = &rest[pos + 6..];
    let end = l_str.find(|c: char| !c.is_ascii_digit()).unwrap_or(l_str.len());
    l_str[..end].parse().unwrap_or(0)
}

fn aggregate_rows(rows: &[Vec<DataValue>], group_col: usize, aggs: &[(usize, AggFn)], col_indices: &[u16]) -> Vec<Vec<DataValue>> {
    if rows.is_empty() { return Vec::new(); }

    let mut groups: Vec<(DataValue, Vec<usize>)> = Vec::new();
    for (ri, row) in rows.iter().enumerate() {
        let key = &row[group_col];
        if let Some((_, members)) = groups.iter_mut().find(|(k, _)| k == key) {
            members.push(ri);
        } else {
            let mut members = Vec::new();
            members.push(ri);
            groups.push((key.clone(), members));
        }
    }

    let mut result = Vec::new();
    for (key, member_rows) in &groups {
        let mut out_row = Vec::new();
        for _ in 0..col_indices.len() { out_row.push(DataValue::Null); }
        out_row[group_col] = key.clone();
        for &(col_pos, ref agg_fn) in aggs {
            let vals: Vec<&DataValue> = member_rows.iter().map(|&ri| &rows[ri][col_pos]).collect();
            out_row[col_pos] = compute_agg(agg_fn, &vals);
        }
        result.push(out_row);
    }
    result
}

fn compute_agg(agg_fn: &AggFn, vals: &[&DataValue]) -> DataValue {
    match agg_fn {
        AggFn::Count => DataValue::Int(vals.len() as i64),
        AggFn::Sum => {
            let sum: f64 = vals.iter().map(|v| value_to_f64(v)).sum();
            DataValue::Float(sum as i64, 0)
        }
        AggFn::Avg => {
            let sum: f64 = vals.iter().map(|v| value_to_f64(v)).sum();
            DataValue::Float((sum / vals.len() as f64) as i64, 0)
        }
        AggFn::Max => {
            let max_val = vals.iter().map(|v| value_to_f64(v)).fold(f64::MIN, |a, b| if a > b { a } else { b });
            DataValue::Float(max_val as i64, 0)
        }
        AggFn::Min => {
            let min_val = vals.iter().map(|v| value_to_f64(v)).fold(f64::MAX, |a, b| if a < b { a } else { b });
            DataValue::Float(min_val as i64, 0)
        }
    }
}

fn parse_coin_ref(query: &str) -> Result<u32, &'static str> {
    let needle = "coin[";
    let start = query.find(needle).ok_or("missing coin[N] reference")? + needle.len();
    let end = query[start..].find(']').ok_or("unclosed coin[N]")?;
    let num: u32 = query[start..start + end].parse().map_err(|_| "invalid coin id")?;
    Ok(num)
}

fn find_column(schema: &[ColumnDef], name: &str) -> Result<u16, &'static str> {
    for (i, col) in schema.iter().enumerate() {
        let col_name = core::str::from_utf8(&col.name).unwrap_or("");
        if col_name == name {
            return Ok(i as u16);
        }
    }
    Err("column not found")
}

fn flatten_rows(rows: &[Vec<DataValue>]) -> Vec<u8> {
    let mut out = Vec::new();
    let row_count = rows.len() as u32;
    out.extend_from_slice(&row_count.to_le_bytes());
    if rows.is_empty() { return out; }
    let col_count = rows[0].len() as u32;
    out.extend_from_slice(&col_count.to_le_bytes());
    for row in rows {
        for val in row {
            encode_value(val, &mut out);
        }
    }
    out
}

fn encode_value(val: &DataValue, buf: &mut Vec<u8>) {
    match val {
        DataValue::Float(mantissa, decimals) => {
            buf.push(0);
            buf.extend_from_slice(&mantissa.to_le_bytes());
            buf.push(*decimals);
        }
        DataValue::Int(v) => {
            buf.push(1);
            buf.extend_from_slice(&v.to_le_bytes());
        }
        DataValue::Text(v) => {
            buf.push(2);
            let len = v.len() as u32;
            buf.extend_from_slice(&len.to_le_bytes());
            buf.extend_from_slice(v);
        }
        DataValue::TimeStamp(v) => {
            buf.push(3);
            buf.extend_from_slice(&v.to_le_bytes());
        }
        DataValue::Bool(v) => {
            buf.push(4);
            buf.push(*v as u8);
        }
        DataValue::Null => {
            buf.push(5);
        }
    }
}
