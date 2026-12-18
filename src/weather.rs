//! Open-Meteo 天气数据：北京的两天预报（不依赖 API key）。

use std::time::Duration;

use serde_json::Value;

#[derive(Debug, Clone)]
pub struct WeatherDay {
    pub label: &'static str,
    pub date: String,
    pub code: u32,
    pub max: f64,
    pub min: f64,
}

#[derive(Debug, Clone)]
pub struct WeatherReport {
    pub city: &'static str,
    pub days: Vec<WeatherDay>,
}

fn weekday_label(date: &str) -> &'static str {
    let mut parts = date.split('-').filter_map(|part| part.parse::<i32>().ok());
    let (Some(mut year), Some(month), Some(day)) = (parts.next(), parts.next(), parts.next())
    else {
        return "未来";
    };
    if month < 3 {
        year -= 1;
    }
    let offsets = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let weekday =
        (year + year / 4 - year / 100 + year / 400 + offsets[(month - 1) as usize] + day) % 7;
    match weekday {
        0 => "周日",
        1 => "周一",
        2 => "周二",
        3 => "周三",
        4 => "周四",
        5 => "周五",
        _ => "周六",
    }
}

pub fn fetch_beijing() -> Result<WeatherReport, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(6))
        .timeout_read(Duration::from_secs(10))
        .timeout_write(Duration::from_secs(6))
        .build();
    let url = "https://api.open-meteo.com/v1/forecast?latitude=39.9042&longitude=116.4074&daily=weather_code,temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=5";
    let body = agent
        .get(url)
        .call()
        .map_err(|error| format!("请求 Open-Meteo 失败：{error}"))?
        .into_string()
        .map_err(|error| format!("读取 Open-Meteo 响应失败：{error}"))?;
    let value: Value = serde_json::from_str(&body)
        .map_err(|error| format!("解析 Open-Meteo 响应失败：{error}"))?;
    let daily = value
        .get("daily")
        .and_then(Value::as_object)
        .ok_or_else(|| "Open-Meteo 响应缺少 daily 字段".to_string())?;
    let times = daily
        .get("time")
        .and_then(Value::as_array)
        .ok_or_else(|| "Open-Meteo 响应缺少日期".to_string())?;
    let codes = daily
        .get("weather_code")
        .and_then(Value::as_array)
        .ok_or_else(|| "Open-Meteo 响应缺少天气代码".to_string())?;
    let maxes = daily
        .get("temperature_2m_max")
        .and_then(Value::as_array)
        .ok_or_else(|| "Open-Meteo 响应缺少最高温".to_string())?;
    let mins = daily
        .get("temperature_2m_min")
        .and_then(Value::as_array)
        .ok_or_else(|| "Open-Meteo 响应缺少最低温".to_string())?;
    if [times, codes, maxes, mins]
        .iter()
        .any(|values| values.len() < 5)
    {
        return Err("Open-Meteo 返回的预报不足五天".to_string());
    }

    let mut days = Vec::with_capacity(5);
    for index in 0..5 {
        let date = times
            .get(index)
            .and_then(Value::as_str)
            .ok_or_else(|| "Open-Meteo 返回的预报格式无效".to_string())?;
        let label = match index {
            0 => "今天",
            1 => "明天",
            2 => "后天",
            _ => weekday_label(date),
        };
        days.push(WeatherDay {
            label,
            date: date.get(5..).unwrap_or(date).to_string(),
            code: codes
                .get(index)
                .and_then(Value::as_u64)
                .ok_or_else(|| "Open-Meteo 返回的天气代码无效".to_string())?
                as u32,
            max: maxes
                .get(index)
                .and_then(Value::as_f64)
                .ok_or_else(|| "Open-Meteo 返回的最高温无效".to_string())?,
            min: mins
                .get(index)
                .and_then(Value::as_f64)
                .ok_or_else(|| "Open-Meteo 返回的最低温无效".to_string())?,
        });
    }
    Ok(WeatherReport {
        city: "北京", days
    })
}
