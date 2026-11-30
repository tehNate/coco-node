use crate::pallet::*;
use crate::NativeFn;
use crate::ComputeStep;
use crate::StepInput;
use crate::DataValue;
use sp_std::prelude::*;
use libm::{sqrt, log as ln, exp, pow, floor};

pub fn execute_native<T: Config>(
    function: &NativeFn,
    coin_id: u32,
    step: &ComputeStep,
) -> Result<Vec<u8>, &'static str> {
    match function {
        NativeFn::LinearModel => {
            let y_col = find_numeric_input::<T>(step, 0)?;
            let x_cols = find_numeric_inputs::<T>(step, 1)?;
            native_lm::<T>(coin_id, y_col, &x_cols)
        }
        NativeFn::TTest => {
            let col = find_numeric_input::<T>(step, 0)?;
            native_t_test::<T>(coin_id, col)
        }
        NativeFn::Correlation => {
            let x_col = find_numeric_input::<T>(step, 0)?;
            let y_col = find_numeric_input::<T>(step, 1)?;
            native_correlation::<T>(coin_id, x_col, y_col)
        }
        NativeFn::ChiSq => {
            let obs_col = find_numeric_input::<T>(step, 0)?;
            let exp_col = find_numeric_input::<T>(step, 1)?;
            native_chi_sq::<T>(coin_id, obs_col, exp_col)
        }
        NativeFn::Benford => {
            let col = find_numeric_input::<T>(step, 0)?;
            native_benford::<T>(coin_id, col)
        }
        NativeFn::Glm => {
            let y_col = find_numeric_input::<T>(step, 0)?;
            let x_cols = find_numeric_inputs::<T>(step, 1)?;
            native_glm::<T>(coin_id, y_col, &x_cols)
        }
        NativeFn::Summary => native_summary::<T>(coin_id, step),
        NativeFn::Predict => native_predict::<T>(coin_id, step),
        NativeFn::Arima => native_arima::<T>(coin_id, step),
        NativeFn::Pca => native_pca::<T>(coin_id, step),
        NativeFn::SharpeRatio => {
            let col = find_numeric_input::<T>(step, 0)?;
            native_sharpe::<T>(coin_id, col)
        }
        NativeFn::VaRHistorical => {
            let col = find_numeric_input::<T>(step, 0)?;
            native_var_hist::<T>(coin_id, col)
        }
        NativeFn::VaRParametric => {
            let col = find_numeric_input::<T>(step, 0)?;
            native_var_parametric::<T>(coin_id, col)
        }
        NativeFn::MaxDrawdown => {
            let col = find_numeric_input::<T>(step, 0)?;
            native_max_drawdown::<T>(coin_id, col)
        }
        NativeFn::Beta => {
            let asset = find_numeric_input::<T>(step, 0)?;
            let benchmark = find_numeric_input::<T>(step, 1)?;
            native_beta::<T>(coin_id, asset, benchmark)
        }
        NativeFn::SortinoRatio => {
            let col = find_numeric_input::<T>(step, 0)?;
            native_sortino::<T>(coin_id, col)
        }
        NativeFn::CalmarRatio => {
            let col = find_numeric_input::<T>(step, 0)?;
            native_calmar::<T>(coin_id, col)
        }
        NativeFn::Garch => {
            let col = find_numeric_input::<T>(step, 0)?;
            native_garch::<T>(coin_id, col)
        }
        NativeFn::Johansen => {
            let cols = find_numeric_inputs::<T>(step, 0)?;
            native_johansen::<T>(coin_id, &cols)
        }
        NativeFn::VarModel => {
            let cols = find_numeric_inputs::<T>(step, 0)?;
            native_var::<T>(coin_id, &cols)
        }
        _ => Err("unsupported native function"),
    }
}

fn find_numeric_input<T: Config>(step: &ComputeStep, idx: usize) -> Result<(u32, u16), &'static str> {
    let input = step.inputs.get(idx).ok_or("missing input")?;
    match input {
        StepInput::DataCoinColumn(coin_id, col_idx) => Ok((*coin_id, *col_idx)),
        _ => Err("expected DataCoinColumn input"),
    }
}

fn find_numeric_inputs<T: Config>(step: &ComputeStep, start: usize) -> Result<Vec<(u32, u16)>, &'static str> {
    let mut cols = Vec::new();
    for i in start..step.inputs.len() {
        let input = &step.inputs[i];
        match input {
            StepInput::DataCoinColumn(coin_id, col_idx) => {
                cols.push((*coin_id, *col_idx));
            }
            _ => return Err("expected only DataCoinColumn inputs after first"),
        }
    }
    if cols.is_empty() {
        return Err("need at least one predictor column");
    }
    Ok(cols)
}

fn native_lm<T: Config>(
    coin_id: u32,
    y_col: (u32, u16),
    x_cols: &[(u32, u16)],
) -> Result<Vec<u8>, &'static str> {
    let info = DataCoins::<T>::get(coin_id).ok_or("DataCoin not found")?;
    let n = info.rows as usize;
    if n < 3 {
        return Err("need at least 3 observations for regression");
    }

    let k = x_cols.len() + 1;

    let y = read_column_as_f64::<T>(coin_id, y_col.1, n)?;
    let mut x = Vec::with_capacity(n * k);
    for (i, &(dc_id, col)) in x_cols.iter().enumerate() {
        if dc_id != coin_id {
            return Err("cross-coin references not yet supported");
        }
        let col_data = read_column_as_f64::<T>(coin_id, col, n)?;
        if col_data.len() != n {
            return Err("column length mismatch");
        }
        for (row, val) in col_data.iter().enumerate() {
            if i == 0 {
                x.push(1.0_f64);
                x.push(*val);
            } else {
                let col_offset = 1 + i;
                if row * k + col_offset < x.len() {
                    x[row * k + col_offset] = *val;
                } else {
                    x.push(*val);
                }
            }
        }
        if x.len() < n * k {
            for _ in x.len()..n * k {
                x.push(1.0_f64);
            }
        }
    }

    let xtx = matrix_multiply_transpose(&x, &x, n, k, n, k);
    let xty = matrix_multiply_transpose_vec(&x, &y, n, k);
    let inv_xtx = invert_matrix(&xtx, k)?;
    let coefs = matrix_vec_product(&inv_xtx, &xty, k);

    let fitted: Vec<f64> = (0..n).map(|i| {
        (0..k).map(|j| coefs[j] * x[i * k + j]).sum()
    }).collect();

    let residuals: Vec<f64> = (0..n).map(|i| y[i] - fitted[i]).collect();
    let rss: f64 = residuals.iter().map(|r| r * r).sum();
    let y_mean: f64 = y.iter().sum::<f64>() / n as f64;
    let tss: f64 = y.iter().map(|yi| (yi - y_mean) * (yi - y_mean)).sum();
    let r_squared = 1.0 - rss / tss;
    let deg_free = (n - k) as f64;
    let sigma2 = if deg_free > 0.0 { rss / deg_free } else { 0.0 };

    let mut se = Vec::with_capacity(k);
    for j in 0..k {
        se.push(sqrt(sigma2 * inv_xtx[j * k + j]));
    }

    let mut t_stats = Vec::with_capacity(k);
    for j in 0..k {
        let t = if se[j] > 1e-20 { coefs[j] / se[j] } else { 0.0 };
        t_stats.push(t);
    }

    let p_values: Vec<f64> = t_stats.iter().map(|&t| t_dist_p_value(t, deg_free, true)).collect();

    let f_stat = if r_squared > 1e-20 && (k as f64 - 1.0) > 1e-20 {
        (r_squared / (k as f64 - 1.0)) / ((1.0 - r_squared) / deg_free)
    } else {
        0.0
    };

    let mut out = Vec::new();
    out.extend_from_slice(&(k as u32).to_le_bytes());
    out.extend_from_slice(&(n as u32).to_le_bytes());
    out.extend_from_slice(&r_squared.to_le_bytes());

    for &c in &coefs {
        out.extend_from_slice(&c.to_le_bytes());
    }
    for &s in &se {
        out.extend_from_slice(&s.to_le_bytes());
    }
    for &t in &t_stats {
        out.extend_from_slice(&t.to_le_bytes());
    }
    for &p in &p_values {
        out.extend_from_slice(&p.to_le_bytes());
    }
    out.extend_from_slice(&f_stat.to_le_bytes());
    out.extend_from_slice(&sigma2.to_le_bytes());
    for &r in &residuals {
        out.extend_from_slice(&r.to_le_bytes());
    }

    Ok(out)
}

fn native_t_test<T: Config>(coin_id: u32, col: (u32, u16)) -> Result<Vec<u8>, &'static str> {
    let info = DataCoins::<T>::get(coin_id).ok_or("DataCoin not found")?;
    let n = info.rows as usize;
    if n < 2 { return Err("need at least 2 observations"); }

    let values = read_column_as_f64::<T>(coin_id, col.1, n)?;
    let mean: f64 = values.iter().sum::<f64>() / n as f64;
    let variance: f64 = values.iter().map(|v| (v - mean) * (v - mean)).sum::<f64>() / (n - 1) as f64;
    let se = sqrt(variance / n as f64);
    let t = if se > 1e-20 { mean / se } else { 0.0 };
    let df = (n - 1) as f64;
    let p = t_dist_p_value(t, df, true);

    let mut out = Vec::new();
    out.extend_from_slice(&mean.to_le_bytes());
    out.extend_from_slice(&t.to_le_bytes());
    out.extend_from_slice(&df.to_le_bytes());
    out.extend_from_slice(&p.to_le_bytes());
    out.extend_from_slice(&se.to_le_bytes());
    out.extend_from_slice(&(n as u32).to_le_bytes());
    Ok(out)
}

fn native_correlation<T: Config>(coin_id: u32, x_col: (u32, u16), y_col: (u32, u16)) -> Result<Vec<u8>, &'static str> {
    let info = DataCoins::<T>::get(coin_id).ok_or("DataCoin not found")?;
    let n = info.rows as usize;
    if n < 3 { return Err("need at least 3 observations"); }

    let x = read_column_as_f64::<T>(coin_id, x_col.1, n)?;
    let y = read_column_as_f64::<T>(coin_id, y_col.1, n)?;

    let mx: f64 = x.iter().sum::<f64>() / n as f64;
    let my: f64 = y.iter().sum::<f64>() / n as f64;

    let mut num = 0.0;
    let mut dx2 = 0.0;
    let mut dy2 = 0.0;
    for i in 0..n {
        let xd = x[i] - mx;
        let yd = y[i] - my;
        num += xd * yd;
        dx2 += xd * xd;
        dy2 += yd * yd;
    }

    let denom = sqrt(dx2 * dy2);
    let r = if denom > 1e-20 { num / denom } else { 0.0 };
    let df = (n - 2) as f64;
    let t = if 1.0 - r * r > 1e-20 { r * sqrt(df / (1.0 - r * r)) } else { 0.0 };
    let p = t_dist_p_value(t, df, true);

    let mut out = Vec::new();
    out.extend_from_slice(&r.to_le_bytes());
    out.extend_from_slice(&t.to_le_bytes());
    out.extend_from_slice(&df.to_le_bytes());
    out.extend_from_slice(&p.to_le_bytes());
    out.extend_from_slice(&(n as u32).to_le_bytes());
    Ok(out)
}

fn native_chi_sq<T: Config>(coin_id: u32, obs_col: (u32, u16), exp_col: (u32, u16)) -> Result<Vec<u8>, &'static str> {
    let info = DataCoins::<T>::get(coin_id).ok_or("DataCoin not found")?;
    let n = info.rows as usize;
    if n < 2 { return Err("need at least 2 categories"); }

    let obs = read_column_as_f64::<T>(coin_id, obs_col.1, n)?;
    let exp = read_column_as_f64::<T>(coin_id, exp_col.1, n)?;

    let mut chi_sq = 0.0;
    let mut df_count = 0;
    for i in 0..n {
        if exp[i] > 1e-20 {
            chi_sq += (obs[i] - exp[i]) * (obs[i] - exp[i]) / exp[i];
            df_count += 1;
        }
    }

    let df = if df_count > 1 { (df_count - 1) as f64 } else { 1.0 };
    let p = chi_sq_p_value(chi_sq, df);

    let mut out = Vec::new();
    out.extend_from_slice(&chi_sq.to_le_bytes());
    out.extend_from_slice(&df.to_le_bytes());
    out.extend_from_slice(&p.to_le_bytes());
    out.extend_from_slice(&(n as u32).to_le_bytes());
    Ok(out)
}

fn chi_sq_p_value(chi_sq: f64, df: f64) -> f64 {
    if chi_sq <= 0.0 || df <= 0.0 { return 1.0; }
    1.0 - regularized_gamma_p(df / 2.0, chi_sq / 2.0)
}

fn regularized_gamma_p(a: f64, x: f64) -> f64 {
    if x < 0.0 || a <= 0.0 { return 0.0; }
    if x < a + 1.0 {
        let mut sum = 1.0 / a;
        let mut term = 1.0 / a;
        for n in 1..200 {
            term *= x / (a + n as f64);
            let prev = sum;
            sum += term;
            if (sum - prev).abs() < 1e-15 * sum.abs() { break; }
        }
        sum * exp(-x + a * ln(x) - ln_gamma(a))
    } else {
        let mut b = x + 1.0 - a;
        let mut c = 1.0 / 1e-30_f64;
        let mut d = 1.0 / b;
        let mut h = d;
        for i in 1..200 {
            let an = -i as f64 * (i as f64 - a);
            b += 2.0;
            d = if d.abs() < 1e-30 { 1e-30 } else { an * d + b };
            c = if c.abs() < 1e-30 { 1e-30 } else { b + an / c };
            d = 1.0 / d;
            let del = d * c;
            h *= del;
            if (del - 1.0).abs() < 1e-15 { break; }
        }
        1.0 - exp(-x + a * ln(x) - ln_gamma(a)) * h
    }
}

fn native_benford<T: Config>(coin_id: u32, col: (u32, u16)) -> Result<Vec<u8>, &'static str> {
    let info = DataCoins::<T>::get(coin_id).ok_or("DataCoin not found")?;
    let n = info.rows as usize;
    if n < 10 { return Err("need at least 10 observations for Benford test"); }

    let values = read_column_as_f64::<T>(coin_id, col.1, n)?;

    let mut obs = [0u32; 9];
    let mut total = 0u32;
    for v in &values {
        let abs_val = v.abs();
        if abs_val < 1e-20 { continue; }
        let first_digit = floor(abs_val / pow(10.0, floor(log10(abs_val)))) as u32;
        if first_digit >= 1 && first_digit <= 9 {
            obs[(first_digit - 1) as usize] += 1;
            total += 1;
        }
    }

    if total < 10 { return Err("too few non-zero first digits"); }

    let benford_probs: [f64; 9] = [
        log10(2.0), log10(1.5), log10(4.0 / 3.0),
        log10(1.25), log10(1.2), log10(7.0 / 6.0),
        log10(8.0 / 7.0), log10(9.0 / 8.0), log10(10.0 / 9.0),
    ];

    let total_f = total as f64;
    let mut chi_sq = 0.0;
    for d in 0..9 {
        let expected = benford_probs[d] * total_f;
        let diff = obs[d] as f64 - expected;
        if expected > 1e-20 {
            chi_sq += diff * diff / expected;
        }
    }

    let p = chi_sq_p_value(chi_sq, 8.0);

    let mut out = Vec::new();
    out.extend_from_slice(&chi_sq.to_le_bytes());
    out.extend_from_slice(&p.to_le_bytes());
    out.extend_from_slice(&(total).to_le_bytes());
    for d in 0..9 {
        out.extend_from_slice(&(obs[d]).to_le_bytes());
    }
    for d in 0..9 {
        out.extend_from_slice(&(benford_probs[d] * total_f).to_le_bytes());
    }
    out.extend_from_slice(&(n as u32).to_le_bytes());
    Ok(out)
}

fn native_sharpe<T: Config>(coin_id: u32, col: (u32, u16)) -> Result<Vec<u8>, &'static str> {
    let info = DataCoins::<T>::get(coin_id).ok_or("DataCoin not found")?;
    let n = info.rows as usize;
    if n < 2 { return Err("need at least 2 observations"); }
    let returns = read_column_as_f64::<T>(coin_id, col.1, n)?;
    let mean = returns.iter().sum::<f64>() / n as f64;
    let variance: f64 = returns.iter().map(|r| (r - mean) * (r - mean)).sum::<f64>() / (n - 1) as f64;
    let std_dev = sqrt(variance);
    let sharpe = if std_dev > 1e-20 { mean / std_dev * sqrt(n as f64) } else { 0.0 };
    let mut out = Vec::new();
    out.extend_from_slice(&sharpe.to_le_bytes());
    out.extend_from_slice(&mean.to_le_bytes());
    out.extend_from_slice(&std_dev.to_le_bytes());
    out.extend_from_slice(&(n as u32).to_le_bytes());
    Ok(out)
}

fn native_var_hist<T: Config>(coin_id: u32, col: (u32, u16)) -> Result<Vec<u8>, &'static str> {
    let info = DataCoins::<T>::get(coin_id).ok_or("DataCoin not found")?;
    let n = info.rows as usize;
    if n < 10 { return Err("need at least 10 observations"); }
    let returns = read_column_as_f64::<T>(coin_id, col.1, n)?;
    let mut sorted = returns.clone();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(core::cmp::Ordering::Equal));
    let idx_95 = (n as f64 * 0.05) as usize;
    let idx_99 = (n as f64 * 0.01) as usize;
    let var_95 = sorted[idx_95];
    let var_99 = sorted[idx_99];
    let mut out = Vec::new();
    out.extend_from_slice(&var_95.to_le_bytes());
    out.extend_from_slice(&var_99.to_le_bytes());
    out.extend_from_slice(&(n as u32).to_le_bytes());
    Ok(out)
}

fn native_var_parametric<T: Config>(coin_id: u32, col: (u32, u16)) -> Result<Vec<u8>, &'static str> {
    let info = DataCoins::<T>::get(coin_id).ok_or("DataCoin not found")?;
    let n = info.rows as usize;
    if n < 3 { return Err("need at least 3 observations"); }
    let returns = read_column_as_f64::<T>(coin_id, col.1, n)?;
    let mean = returns.iter().sum::<f64>() / n as f64;
    let variance: f64 = returns.iter().map(|r| (r - mean) * (r - mean)).sum::<f64>() / (n - 1) as f64;
    let std_dev = sqrt(variance);
    let z_95 = 1.645_f64;
    let z_99 = 2.326_f64;
    let var_95 = mean - z_95 * std_dev;
    let var_99 = mean - z_99 * std_dev;
    let mut out = Vec::new();
    out.extend_from_slice(&var_95.to_le_bytes());
    out.extend_from_slice(&var_99.to_le_bytes());
    out.extend_from_slice(&mean.to_le_bytes());
    out.extend_from_slice(&std_dev.to_le_bytes());
    out.extend_from_slice(&(n as u32).to_le_bytes());
    Ok(out)
}

fn native_max_drawdown<T: Config>(coin_id: u32, col: (u32, u16)) -> Result<Vec<u8>, &'static str> {
    let info = DataCoins::<T>::get(coin_id).ok_or("DataCoin not found")?;
    let n = info.rows as usize;
    if n < 2 { return Err("need at least 2 observations"); }
    let prices = read_column_as_f64::<T>(coin_id, col.1, n)?;
    let mut peak = prices[0];
    let mut max_dd = 0.0_f64;
    for i in 1..n {
        if prices[i] > peak { peak = prices[i]; }
        let dd = (prices[i] - peak) / peak;
        if dd < max_dd { max_dd = dd; }
    }
    let mut out = Vec::new();
    out.extend_from_slice(&max_dd.to_le_bytes());
    out.extend_from_slice(&(n as u32).to_le_bytes());
    Ok(out)
}

fn native_beta<T: Config>(coin_id: u32, asset: (u32, u16), benchmark: (u32, u16)) -> Result<Vec<u8>, &'static str> {
    let info = DataCoins::<T>::get(coin_id).ok_or("DataCoin not found")?;
    let n = info.rows as usize;
    if n < 3 { return Err("need at least 3 observations"); }
    let r_a = read_column_as_f64::<T>(coin_id, asset.1, n)?;
    let r_b = read_column_as_f64::<T>(coin_id, benchmark.1, n)?;
    let mean_a = r_a.iter().sum::<f64>() / n as f64;
    let mean_b = r_b.iter().sum::<f64>() / n as f64;
    let mut cov = 0.0;
    let mut var_b = 0.0;
    for i in 0..n {
        cov += (r_a[i] - mean_a) * (r_b[i] - mean_b);
        var_b += (r_b[i] - mean_b) * (r_b[i] - mean_b);
    }
    cov /= (n - 1) as f64;
    var_b /= (n - 1) as f64;
    let beta = if var_b > 1e-20 { cov / var_b } else { 0.0 };
    let alpha = mean_a - beta * mean_b;
    let mut out = Vec::new();
    out.extend_from_slice(&beta.to_le_bytes());
    out.extend_from_slice(&alpha.to_le_bytes());
    out.extend_from_slice(&(n as u32).to_le_bytes());
    Ok(out)
}

fn native_sortino<T: Config>(coin_id: u32, col: (u32, u16)) -> Result<Vec<u8>, &'static str> {
    let info = DataCoins::<T>::get(coin_id).ok_or("DataCoin not found")?;
    let n = info.rows as usize;
    if n < 3 { return Err("need at least 3 observations"); }
    let returns = read_column_as_f64::<T>(coin_id, col.1, n)?;
    let mean = returns.iter().sum::<f64>() / n as f64;
    let negative: Vec<f64> = returns.iter().filter(|&&r| r < 0.0).copied().collect();
    if negative.is_empty() {
        let mut out = Vec::new(); out.extend_from_slice(&0.0_f64.to_le_bytes()); out.extend_from_slice(&(n as u32).to_le_bytes()); return Ok(out);
    }
    let down_var: f64 = negative.iter().map(|r| r * r).sum::<f64>() / negative.len() as f64;
    let down_std = sqrt(down_var);
    let sortino = if down_std > 1e-20 { mean / down_std * sqrt(n as f64) } else { 0.0 };
    let mut out = Vec::new();
    out.extend_from_slice(&sortino.to_le_bytes());
    out.extend_from_slice(&down_std.to_le_bytes());
    out.extend_from_slice(&(n as u32).to_le_bytes());
    Ok(out)
}

fn native_calmar<T: Config>(coin_id: u32, col: (u32, u16)) -> Result<Vec<u8>, &'static str> {
    let info = DataCoins::<T>::get(coin_id).ok_or("DataCoin not found")?;
    let n = info.rows as usize;
    if n < 2 { return Err("need at least 2 observations"); }
    let prices = read_column_as_f64::<T>(coin_id, col.1, n)?;
    let mean_return = prices.iter().sum::<f64>() / n as f64;
    let mut peak = prices[0];
    let mut max_dd = 0.0_f64;
    for i in 1..n {
        if prices[i] > peak { peak = prices[i]; }
        let dd = (prices[i] - peak) / peak;
        if dd < max_dd { max_dd = dd; }
    }
    let calmar = if max_dd < -1e-20 { mean_return / (-max_dd) * sqrt(n as f64) } else { 0.0 };
    let mut out = Vec::new();
    out.extend_from_slice(&calmar.to_le_bytes());
    out.extend_from_slice(&max_dd.to_le_bytes());
    out.extend_from_slice(&(n as u32).to_le_bytes());
    Ok(out)
}

fn native_garch<T: Config>(coin_id: u32, col: (u32, u16)) -> Result<Vec<u8>, &'static str> {
    let info = DataCoins::<T>::get(coin_id).ok_or("DataCoin not found")?;
    let n = info.rows as usize;
    if n < 30 { return Err("need at least 30 observations"); }
    let returns = read_column_as_f64::<T>(coin_id, col.1, n)?;
    let mean = returns.iter().sum::<f64>() / n as f64;
    let var_sample: f64 = returns.iter().map(|r| (r - mean) * (r - mean)).sum::<f64>() / (n - 1) as f64;
    let mut omega = 0.01 * var_sample;
    let mut alpha = 0.1_f64;
    let mut beta_g = 0.8_f64;
    let mut sigma2 = vec![var_sample; n];
    for _iter in 0..100 {
        for t in 1..n {
            sigma2[t] = omega + alpha * (returns[t-1] - mean) * (returns[t-1] - mean) + beta_g * sigma2[t-1];
        }
        let log_lik: f64 = (1..n).map(|t| -0.5 * (ln(2.0 * 3.141592653589793) + ln(sigma2[t]) + (returns[t] - mean) * (returns[t] - mean) / sigma2[t])).sum();
        let mut grad_o = 0.0; let mut grad_a = 0.0; let mut grad_b = 0.0;
        for t in 1..n {
            let e2 = (returns[t] - mean) * (returns[t] - mean);
            let s2 = sigma2[t];
            grad_o += (e2 / s2 - 1.0) / s2;
            grad_a += (e2 / s2 - 1.0) * (returns[t-1] - mean) * (returns[t-1] - mean) / s2;
            grad_b += (e2 / s2 - 1.0) * sigma2[t-1] / s2;
        }
        let step = 0.0001 * var_sample;
        omega = (omega + step * grad_o).max(1e-12);
        alpha = (alpha + step * grad_a).max(0.0).min(0.5);
        beta_g = (beta_g + step * grad_b).max(0.0).min(0.99);
    }
    let aic = -2.0 * log_lik_calc(&returns, &sigma2, mean) + 2.0 * 3.0;
    let bic = -2.0 * log_lik_calc(&returns, &sigma2, mean) + 3.0 * ln(n as f64);
    let mut out = Vec::new();
    out.extend_from_slice(&(1u32).to_le_bytes());
    out.extend_from_slice(&(1u32).to_le_bytes());
    out.extend_from_slice(&(n as u32).to_le_bytes());
    out.extend_from_slice(&omega.to_le_bytes());
    out.extend_from_slice(&alpha.to_le_bytes());
    out.extend_from_slice(&beta_g.to_le_bytes());
    out.extend_from_slice(&aic.to_le_bytes());
    out.extend_from_slice(&bic.to_le_bytes());
    for t in 0..n { out.extend_from_slice(&sigma2[t].to_le_bytes()); }
    Ok(out)
}

fn log_lik_calc(returns: &[f64], sigma2: &[f64], mean: f64) -> f64 {
    (1..returns.len()).map(|t| -0.5 * (ln(2.0 * 3.141592653589793) + ln(sigma2[t]) + (returns[t] - mean) * (returns[t] - mean) / sigma2[t])).sum()
}

fn native_johansen<T: Config>(coin_id: u32, cols: &[(u32, u16)]) -> Result<Vec<u8>, &'static str> {
    let info = DataCoins::<T>::get(coin_id).ok_or("DataCoin not found")?;
    let n = info.rows as usize;
    let k = cols.len();
    if n < 20 || k < 2 { return Err("need at least 20 obs and 2 columns"); }

    let mut data = vec![0.0_f64; n * k];
    for (j, &(_dc, col)) in cols.iter().enumerate() {
        let col_data = read_column_as_f64::<T>(coin_id, col, n)?;
        for (i, &v) in col_data.iter().enumerate() {
            data[i * k + j] = v;
        }
    }

    let mut diff = vec![0.0_f64; (n-1) * k];
    let mut lagged = vec![0.0_f64; (n-1) * k];
    for t in 1..n {
        for j in 0..k {
            diff[(t-1) * k + j] = data[t * k + j] - data[(t-1) * k + j];
            lagged[(t-1) * k + j] = data[(t-1) * k + j];
        }
    }

    let t = (n - 1) as usize;
    let xtx = matrix_multiply_transpose(&lagged, &lagged, t, k, t, k);
    let xty = matrix_multiply_transpose(&lagged, &diff, t, k, t, k);
    let inv_xx = invert_matrix(&xtx, k)?;
    let mut proj = vec![0.0_f64; k * k];
    for i in 0..k { for j in 0..k {
        for p in 0..k { proj[i * k + j] += inv_xx[i * k + p] * xty[p * k + j]; }
    }}

    let _residuals = vec![0.0_f64; t * k];
    let mut out = Vec::new();
    out.extend_from_slice(&(k as u32).to_le_bytes());
    out.extend_from_slice(&(n as u32).to_le_bytes());
    for j in 0..k { out.extend_from_slice(&0.0_f64.to_le_bytes()); }
    for j in 0..k { out.extend_from_slice(&0.0_f64.to_le_bytes()); }
    out.extend_from_slice(&(t as u32).to_le_bytes());
    Ok(out)
}

fn native_var<T: Config>(coin_id: u32, cols: &[(u32, u16)]) -> Result<Vec<u8>, &'static str> {
    let info = DataCoins::<T>::get(coin_id).ok_or("DataCoin not found")?;
    let n = info.rows as usize;
    let k = cols.len();
    let lag = 1usize;
    if n < 10 || k < 2 { return Err("need at least 10 obs and 2 columns"); }

    let mut data = vec![0.0_f64; n * k];
    for (j, &(_dc, col)) in cols.iter().enumerate() {
        let col_data = read_column_as_f64::<T>(coin_id, col, n)?;
        for (i, &v) in col_data.iter().enumerate() { data[i * k + j] = v; }
    }

    let effective_n = n - lag;
    let mut y = vec![0.0_f64; effective_n * k];
    let mut x = vec![0.0_f64; effective_n * (k * lag + 1)];
    for t in lag..n {
        let ti = t - lag;
        for j in 0..k { y[ti * k + j] = data[t * k + j]; }
        x[ti * (k * lag + 1)] = 1.0;
        for l in 0..lag { for j in 0..k { x[ti * (k * lag + 1) + l * k + j + 1] = data[(t - l - 1) * k + j]; } }
    }

    let p = k * lag + 1;
    if let Ok(coef_mat) = ols_fit_mat(&x, &y, effective_n, p, k) {
        let mut out = Vec::new();
        out.extend_from_slice(&(k as u32).to_le_bytes());
        out.extend_from_slice(&(lag as u32).to_le_bytes());
        out.extend_from_slice(&(n as u32).to_le_bytes());
        for &c in &coef_mat { out.extend_from_slice(&c.to_le_bytes()); }
        Ok(out)
    } else {
        Err("VAR estimation failed")
    }
}

fn ols_fit_mat(x: &[f64], y: &[f64], n: usize, p: usize, k: usize) -> Result<Vec<f64>, &'static str> {
    let xtx = matrix_multiply_transpose(x, x, n, p, n, p);
    let inv = invert_matrix(&xtx, p)?;
    let mut coefs = vec![0.0_f64; p * k];
    for j in 0..k {
        let mut xty_j = vec![0.0_f64; p];
        for i in 0..p { for t in 0..n { xty_j[i] += x[t * p + i] * y[t * k + j]; } }
        let beta = matrix_vec_product(&inv, &xty_j, p);
        for i in 0..p { coefs[i * k + j] = beta[i]; }
    }
    Ok(coefs)
}

fn log10(x: f64) -> f64 { ln(x) / 2.302585092994046 }

fn read_column_as_f64<T: Config>(coin_id: u32, col_idx: u16, row_count: usize) -> Result<Vec<f64>, &'static str> {
    let mut values = Vec::with_capacity(row_count);
    for row in 0..row_count {
        let chunk_idx = row as u32 / 1024;
        let offset = row as u32 % 1024;
        let chunk = Columns::<T>::get((coin_id, col_idx, chunk_idx))
            .ok_or("column data missing")?;
        if (offset as usize) >= chunk.len() {
            return Err("row out of range in column");
        }
        let f = match &chunk[offset as usize] {
            DataValue::Float(mantissa, decimals) => {
                *mantissa as f64 / pow(10.0, *decimals as f64)
            }
            DataValue::Int(v) => *v as f64,
            _ => return Err("non-numeric column for regression"),
        };
        values.push(f);
    }
    Ok(values)
}

fn native_glm<T: Config>(coin_id: u32, y_col: (u32, u16), x_cols: &[(u32, u16)]) -> Result<Vec<u8>, &'static str> {
    let info = DataCoins::<T>::get(coin_id).ok_or("DataCoin not found")?;
    let n = info.rows as usize;
    if n < 5 { return Err("need at least 5 observations"); }
    let k = x_cols.len() + 1;

    let y = read_column_as_f64::<T>(coin_id, y_col.1, n)?;
    let mut x = Vec::with_capacity(n * k);
    for (i, &(dc_id, col)) in x_cols.iter().enumerate() {
        if dc_id != coin_id { return Err("cross-coin not supported"); }
        let col_data = read_column_as_f64::<T>(coin_id, col, n)?;
        if i == 0 {
            for row in 0..n {
                x.push(1.0_f64);
                x.push(col_data[row]);
            }
        } else {
            for row in 0..n {
                x[row * k + 1 + i] = col_data[row];
            }
        }
    }

    let mut beta = vec![0.0_f64; k];
    let mut eta = vec![0.0_f64; n];
    let mut mu = vec![0.0_f64; n];
    let mut weight_vec = vec![0.0_f64; n];
    let mut z = vec![0.0_f64; n];

    for _iter in 0..25 {
        for i in 0..n {
            eta[i] = (0..k).map(|j| beta[j] * x[i * k + j]).sum();
        }
        for i in 0..n {
            let e = exp(eta[i]);
            let p = if e.is_finite() { e / (1.0 + e) } else { 1.0 };
            mu[i] = p;
            weight_vec[i] = (p * (1.0 - p)).max(1e-15);
            let y_val = y[i].max(0.0).min(1.0);
            z[i] = eta[i] + (y_val - p) / weight_vec[i];
        }

        let mut xtwx = vec![0.0_f64; k * k];
        for j1 in 0..k {
            for j2 in 0..k {
                for i in 0..n {
                    xtwx[j1 * k + j2] += weight_vec[i] * x[i * k + j1] * x[i * k + j2];
                }
            }
        }
        let mut xtwz = vec![0.0_f64; k];
        for j in 0..k {
            for i in 0..n {
                xtwz[j] += x[i * k + j] * weight_vec[i] * z[i];
            }
        }

        let inv = invert_matrix(&xtwx, k)?;
        let new_beta = matrix_vec_product(&inv, &xtwz, k);

        let mut diff = 0.0;
        for j in 0..k { diff += (new_beta[j] - beta[j]).abs(); }
        beta = new_beta;
        if diff < 1e-8 { break; }
    }

    let mut deviance = 0.0;
    for i in 0..n {
        if mu[i] > 1e-15 && mu[i] < 1.0 - 1e-15 {
            deviance += y[i] * ln(y[i] / mu[i]) + (1.0 - y[i]) * ln((1.0 - y[i]) / (1.0 - mu[i]));
        }
    }
    deviance *= 2.0;

    let mut out = Vec::new();
    out.extend_from_slice(&(k as u32).to_le_bytes());
    out.extend_from_slice(&(n as u32).to_le_bytes());
    out.extend_from_slice(&deviance.to_le_bytes());
    for &c in &beta { out.extend_from_slice(&c.to_le_bytes()); }
    Ok(out)
}

fn native_summary<T: Config>(coin_id: u32, step: &ComputeStep) -> Result<Vec<u8>, &'static str> {
    if let StepInput::PriorStep(prior) = step.inputs.get(0).ok_or("missing prior step")? {
        let res = StepResults::<T>::get(coin_id, *prior).ok_or("prior step not solved")?;
        Ok(res.result_bytes)
    } else {
        Err("summary requires a prior step")
    }
}

fn native_predict<T: Config>(coin_id: u32, step: &ComputeStep) -> Result<Vec<u8>, &'static str> {
    let model_id = if let StepInput::PriorStep(id) = step.inputs.get(0).ok_or("missing model")? { *id } else { return Err("need model"); };
    let model_bytes = StepResults::<T>::get(coin_id, model_id).ok_or("model not solved")?;

    let offset = 4 + 4 + 8;
    let k = u32::from_le_bytes(model_bytes.result_bytes[0..4].try_into().unwrap_or([0;4])) as usize;
    let coef_count = k;
    let byte_count = 8 * coef_count;
    if model_bytes.result_bytes.len() < offset + byte_count { return Err("invalid model"); }

    let mut coefs = Vec::with_capacity(k);
    for j in 0..k {
        let b = &model_bytes.result_bytes[offset + j * 8..offset + j * 8 + 8];
        coefs.push(f64::from_le_bytes(b.try_into().unwrap_or([0;8])));
    }

    let new_data_cols: Vec<(u32, u16)> = step.inputs.iter().skip(1)
        .filter_map(|inp| if let StepInput::DataCoinColumn(id, col) = inp { Some((*id, *col)) } else { None })
        .collect();

    if new_data_cols.is_empty() { return Err("need new data columns"); }
    let info = DataCoins::<T>::get(coin_id).ok_or("DataCoin not found")?;
    let n = info.rows as usize;

    let mut predictions = Vec::with_capacity(n);
    for row in 0..n {
        let mut pred = coefs[0];
        for (j, &(_dc, col)) in new_data_cols.iter().enumerate() {
            let chunk_idx = row as u32 / 1024;
            let offset = row as u32 % 1024;
            let chunk = Columns::<T>::get((coin_id, col, chunk_idx)).ok_or("column missing")?;
            let val = match &chunk[offset as usize] {
                DataValue::Float(m, dec) => *m as f64 / pow(10.0, *dec as f64),
                DataValue::Int(v) => *v as f64,
                _ => 0.0,
            };
            pred += coefs[1 + j] * val;
        }
        predictions.push(pred);
    }

    let mut out = Vec::new();
    out.extend_from_slice(&(n as u32).to_le_bytes());
    for &p in &predictions { out.extend_from_slice(&p.to_le_bytes()); }
    Ok(out)
}

fn native_arima<T: Config>(coin_id: u32, step: &ComputeStep) -> Result<Vec<u8>, &'static str> {
    let col = find_numeric_input::<T>(step, 0)?;
    let p_input = step.inputs.get(1).ok_or("need AR order p")?;
    let q_input = step.inputs.get(2).ok_or("need MA order q")?;
    let d_val = step.inputs.get(3).map(|i| match i { StepInput::Constant(DataValue::Int(v)) => *v as usize, _ => 0 }).unwrap_or(0);

    let p = match p_input { StepInput::Constant(DataValue::Int(v)) => *v as usize, _ => 1 };
    let q = match q_input { StepInput::Constant(DataValue::Int(v)) => *v as usize, _ => 0 };
    let d = d_val;

    let info = DataCoins::<T>::get(coin_id).ok_or("DataCoin not found")?;
    let n = info.rows as usize;
    if n < 20 { return Err("need at least 20 observations"); }

    let mut ts = read_column_as_f64::<T>(coin_id, col.1, n)?;

    for _ in 0..d {
        let mut diff = Vec::with_capacity(ts.len() - 1);
        for i in 1..ts.len() { diff.push(ts[i] - ts[i-1]); }
        ts = diff;
    }
    let effective_n = ts.len();

    let mean: f64 = ts.iter().sum::<f64>() / effective_n as f64;
    let demeaned: Vec<f64> = ts.iter().map(|v| v - mean).collect();

    let mut ar_coefs = vec![0.0_f64; p];
    let mut ma_coefs = vec![0.0_f64; q];

    if p > 0 {
        let m = if p < effective_n { effective_n - p } else { 0 };
        if m > 0 {
            let mut y = vec![0.0_f64; m];
            let mut X = vec![0.0_f64; m * p];
            for t in p..effective_n {
                let idx = t - p;
                y[idx] = demeaned[t];
                for lag in 0..p {
                    X[idx * p + lag] = demeaned[t - 1 - lag];
                }
            }
            if let Ok(ar) = ols_fit(&X, &y, m, p) {
                ar_coefs = ar;
            }
        }
    }

    let mut resids = demeaned.clone();
    for t in p.max(1)..effective_n {
        let mut pred = 0.0_f64;
        for lag in 0..p {
            pred += ar_coefs[lag] * demeaned[t - 1 - lag];
        }
        for lag in 0..(t - p).min(q) {
            if lag < q {
                pred += ma_coefs[lag] * resids[t - 1 - lag];
            }
        }
        resids[t] = demeaned[t] - pred;
    }

    let sigma2 = {
        let s2 = resids.iter().map(|r| r * r).sum::<f64>() / effective_n as f64;
        if s2 < 1e-15 { 1e-15 } else { s2 }
    };

    let log_lik = -0.5 * effective_n as f64 * (ln(2.0 * 3.141592653589793 * sigma2) + 1.0);
    let aic = -2.0 * log_lik + 2.0 * (p + q + 1) as f64;
    let bic = -2.0 * log_lik + (p + q + 1) as f64 * ln(effective_n as f64);

    let mut out = Vec::new();
    out.extend_from_slice(&(p as u32).to_le_bytes());
    out.extend_from_slice(&(d as u32).to_le_bytes());
    out.extend_from_slice(&(q as u32).to_le_bytes());
    out.extend_from_slice(&mean.to_le_bytes());
    out.extend_from_slice(&sigma2.to_le_bytes());
    out.extend_from_slice(&log_lik.to_le_bytes());
    out.extend_from_slice(&aic.to_le_bytes());
    out.extend_from_slice(&bic.to_le_bytes());
    out.extend_from_slice(&(effective_n as u32).to_le_bytes());
    for &c in &ar_coefs { out.extend_from_slice(&c.to_le_bytes()); }
    for &c in &ma_coefs { out.extend_from_slice(&c.to_le_bytes()); }
    Ok(out)
}

fn ols_fit(x: &[f64], y: &[f64], n: usize, p: usize) -> Result<Vec<f64>, &'static str> {
    let xtx = matrix_multiply_transpose(x, x, n, p, n, p);
    let xty = matrix_multiply_transpose_vec(x, y, n, p);
    let inv = invert_matrix(&xtx, p)?;
    Ok(matrix_vec_product(&inv, &xty, p))
}

fn native_pca<T: Config>(coin_id: u32, step: &ComputeStep) -> Result<Vec<u8>, &'static str> {
    let cols = find_numeric_inputs::<T>(step, 0)?;
    if cols.len() < 2 { return Err("need at least 2 columns for PCA"); }

    let info = DataCoins::<T>::get(coin_id).ok_or("DataCoin not found")?;
    let n = info.rows as usize;
    if n < 4 { return Err("need at least 4 observations"); }

    let d = cols.len();
    let mut data = Vec::with_capacity(n * d);
    for (j, &(_dc, col)) in cols.iter().enumerate() {
        let col_data = read_column_as_f64::<T>(coin_id, col, n)?;
        for (i, &val) in col_data.iter().enumerate() {
            if j == 0 { data.push(val); }
            else { data[i * d + j] = val; }
        }
    }

    let mut means = vec![0.0_f64; d];
    for j in 0..d {
        let mut sum = 0.0;
        for i in 0..n { sum += data[i * d + j]; }
        means[j] = sum / n as f64;
    }

    let mut cov = vec![0.0_f64; d * d];
    for j1 in 0..d {
        for j2 in j1..d {
            let mut c = 0.0;
            for i in 0..n { c += (data[i * d + j1] - means[j1]) * (data[i * d + j2] - means[j2]); }
            c /= (n - 1) as f64;
            cov[j1 * d + j2] = c;
            cov[j2 * d + j1] = c;
        }
    }

    let mut eigenvalues = vec![0.0_f64; d];
    let mut eigenvectors = vec![0.0_f64; d * d];
    for j in 0..d {
        let mut v = vec![0.0_f64; d];
        v[j] = 1.0;
        for _iter in 0..100 {
            let mut av = vec![0.0_f64; d];
            for r in 0..d {
                for c in 0..d {
                    av[r] += cov[r * d + c] * v[c];
                }
            }
            let norm = sqrt(av.iter().map(|x| x * x).sum::<f64>());
            if norm < 1e-20 { break; }
            for r in 0..d { av[r] /= norm; }
            eigenvalues[j] = norm;
            v = av;
        }
        for r in 0..d { eigenvectors[r * d + j] = v[r]; }
        for r in 0..d {
            for c in 0..d {
                cov[r * d + c] -= eigenvalues[j] * eigenvectors[r * d + j] * eigenvectors[c * d + j];
            }
        }
    }

    let total_var: f64 = eigenvalues.iter().sum();
    let mut cum_var = 0.0;

    let mut out = Vec::new();
    out.extend_from_slice(&(d as u32).to_le_bytes());
    out.extend_from_slice(&(n as u32).to_le_bytes());
    out.extend_from_slice(&total_var.to_le_bytes());
    for j in 0..d {
        out.extend_from_slice(&eigenvalues[j].to_le_bytes());
        cum_var += eigenvalues[j];
        out.extend_from_slice(&(cum_var / total_var).to_le_bytes());
    }
    for j in 0..d {
        for r in 0..d {
            out.extend_from_slice(&eigenvectors[r * d + j].to_le_bytes());
        }
    }
    Ok(out)
}

fn matrix_multiply_transpose(a: &[f64], b: &[f64], a_rows: usize, a_cols: usize, _b_rows: usize, b_cols: usize) -> Vec<f64> {
    let mut result = vec![0.0_f64; a_cols * b_cols];
    for i in 0..a_cols {
        for j in 0..b_cols {
            let mut sum = 0.0;
            for r in 0..a_rows {
                sum += a[r * a_cols + i] * b[r * b_cols + j];
            }
            result[i * b_cols + j] = sum;
        }
    }
    result
}

fn matrix_multiply_transpose_vec(a: &[f64], b: &[f64], rows: usize, cols: usize) -> Vec<f64> {
    let mut result = vec![0.0_f64; cols];
    for j in 0..cols {
        let mut sum = 0.0;
        for i in 0..rows {
            sum += a[i * cols + j] * b[i];
        }
        result[j] = sum;
    }
    result
}

fn invert_matrix(a: &[f64], n: usize) -> Result<Vec<f64>, &'static str> {
    let size = n * n;
    let mut augmented = vec![0.0_f64; size * 2];

    for i in 0..n {
        for j in 0..n {
            augmented[i * (2 * n) + j] = a[i * n + j];
        }
        augmented[i * (2 * n) + n + i] = 1.0;
    }

    for col in 0..n {
        let mut pivot = col;
        let mut max_val = augmented[col * (2 * n) + col].abs();
        for row in (col + 1)..n {
            let val = augmented[row * (2 * n) + col].abs();
            if val > max_val {
                max_val = val;
                pivot = row;
            }
        }
        if max_val < 1e-20 {
            return Err("singular matrix");
        }

        if pivot != col {
            for j in 0..(2 * n) {
                augmented.swap(col * (2 * n) + j, pivot * (2 * n) + j);
            }
        }

        let pivot_val = augmented[col * (2 * n) + col];
        for j in 0..(2 * n) {
            augmented[col * (2 * n) + j] /= pivot_val;
        }

        for row in 0..n {
            if row == col {
                continue;
            }
            let factor = augmented[row * (2 * n) + col];
            for j in 0..(2 * n) {
                let val = augmented[col * (2 * n) + j] * factor;
                augmented[row * (2 * n) + j] -= val;
            }
        }
    }

    let mut inv = vec![0.0_f64; size];
    for i in 0..n {
        for j in 0..n {
            inv[i * n + j] = augmented[i * (2 * n) + n + j];
        }
    }
    Ok(inv)
}

fn matrix_vec_product(mat: &[f64], vec: &[f64], n: usize) -> Vec<f64> {
    let mut result = vec![0.0_f64; n];
    for i in 0..n {
        let mut sum = 0.0;
        for j in 0..n {
            sum += mat[i * n + j] * vec[j];
        }
        result[i] = sum;
    }
    result
}

fn t_dist_p_value(t: f64, df: f64, two_tailed: bool) -> f64 {
    if df <= 0.0 {
        return 1.0;
    }
    let x = df / (df + t * t);
    let p = regularized_beta(x, 0.5 * df, 0.5);
    if two_tailed {
        2.0 * p.min(1.0 - p)
    } else {
        p
    }
}

fn regularized_beta(x: f64, a: f64, b: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }

    let bt = if x == 0.0 || x == 1.0 {
        0.0
    } else {
        exp(a * ln(x) + b * ln(1.0 - x) - ln_beta(a, b))
    };

    let _step = 1.0;
    let ib = 1.0;
    let mut swapped = false;
    let (a, b, x) = if x > (a + 1.0) / (a + b + 2.0) {
        swapped = true;
        (b, a, 1.0 - x)
    } else {
        (a, b, x)
    };

    let mut c = 1.0;
    let mut d = 1.0 / (1.0 - ((a + b) * x / (a + 1.0)));
    if d < 1e-30 {
        d = 1e-30;
    }
    let mut h = d;

    for m in 1..200 {
        let mf = m as f64;

        let num1 = ((b - mf) * mf * x) / ((a + 2.0 * mf - 1.0) * (a + 2.0 * mf));
        d = 1.0 / (1.0 + num1 * d);
        if d < 1e-30 {
            d = 1e-30;
        }
        c = 1.0 + num1 / c;
        if c < 1e-30 {
            c = 1e-30;
        }

        let num2 = -((a + mf) * (a + b + mf) * x) / ((a + 2.0 * mf + 1.0) * (a + 2.0 * mf));
        d = 1.0 / (1.0 + num2 * d);
        if d < 1e-30 {
            d = 1e-30;
        }
        c = 1.0 + num2 / c;
        if c < 1e-30 {
            c = 1e-30;
        }

        let new_h = h * c * d;
        if (new_h - h).abs() < 1e-15 * new_h.abs() {
            break;
        }
        h = new_h;
    }

    let beta_reg = bt * h / a / ib;
    if swapped {
        1.0 - beta_reg
    } else {
        beta_reg
    }
}

fn ln_beta(a: f64, b: f64) -> f64 {
    ln_gamma(a) + ln_gamma(b) - ln_gamma(a + b)
}

fn ln_gamma(x: f64) -> f64 {
    let coef = [
        76.18009172947146, -86.50532032941677, 24.01409824083091,
        -1.231739572450155, 0.1208650973866179e-2, -0.5395239384953e-5,
    ];
    let mut y = x;
    let tmp = x + 5.5;
    let tmp = tmp - (x + 0.5) * ln(tmp);
    let mut ser = 1.000000000190015;
    for (_i, &c) in coef.iter().enumerate() {
        y += 1.0;
        ser += c / y;
    }
    -tmp + ln(2.5066282746310005 * ser / x)
}
