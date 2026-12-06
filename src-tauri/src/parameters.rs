use super::*;
#[derive(Serialize, Deserialize, Clone, PartialEq)]
pub struct Parameters {
    pub context: u32,
    pub gpu_layers: u32,
    pub parallel: u32,
    pub predict: i32,
    pub temperature: f64,
    pub top_p: f64,
    pub top_k: u32,
    pub min_p: f64,
    pub flash: bool,
    pub jinja: bool,
    pub mtp: bool,
    pub draft_max: u32,
    pub draft_min: f64,
}
impl Parameters {
    pub fn read(args: &[String]) -> Self {
        let value = |key: &str, default: &str| {
            args.iter()
                .position(|x| x == key)
                .and_then(|i| args.get(i + 1))
                .map(String::as_str)
                .unwrap_or(default)
                .to_string()
        };
        Self {
            context: value("-c", "32768").parse().unwrap_or(32768),
            gpu_layers: value("-ngl", "99").parse().unwrap_or(99),
            parallel: value("-np", "1").parse().unwrap_or(1),
            predict: value("-n", "-1").parse().unwrap_or(-1),
            temperature: value("--temp", "1.0").parse().unwrap_or(1.0),
            top_p: value("--top-p", "0.95").parse().unwrap_or(0.95),
            top_k: value("--top-k", "20").parse().unwrap_or(20),
            min_p: value("--min-p", "0").parse().unwrap_or(0.0),
            flash: value("-fa", "on") == "on",
            jinja: args.iter().any(|x| x == "--jinja"),
            mtp: value("--spec-type", "") == "draft-mtp",
            draft_max: value("--spec-draft-n-max", "3").parse().unwrap_or(3),
            draft_min: value("--spec-draft-p-min", "0.1").parse().unwrap_or(0.1),
        }
    }
    pub fn apply(&self, args: &[String]) -> Result<Vec<String>, String> {
        if !(512..=1_048_576).contains(&self.context)
            || self.gpu_layers > 999
            || !(1..=64).contains(&self.parallel)
            || !(-1..=1_048_576).contains(&self.predict)
            || !(1..=16).contains(&self.draft_max)
            || self.top_k > 1000
        {
            return Err("上下文、GPU 层数、并发或 Token 数超出允许范围".into());
        }
        for (value, max) in [
            (self.temperature, 10.0),
            (self.top_p, 1.0),
            (self.min_p, 1.0),
            (self.draft_min, 1.0),
        ] {
            if !value.is_finite() || value < 0.0 || value > max {
                return Err("采样参数必须是合法数值，概率范围为 0–1".into());
            }
        }
        let managed = [
            "-c",
            "--ctx-size",
            "-ngl",
            "--n-gpu-layers",
            "-np",
            "--parallel",
            "-n",
            "--n-predict",
            "--temp",
            "--top-p",
            "--top-k",
            "--min-p",
            "-fa",
            "--flash-attn",
            "--spec-type",
            "--spec-draft-n-max",
            "--spec-draft-p-min",
        ];
        let mut result = vec![];
        let mut i = 0;
        while i < args.len() {
            let key = args[i].split('=').next().unwrap();
            if managed.contains(&key) {
                i += if args[i].contains('=') { 1 } else { 2 };
            } else if args[i] == "--jinja" || args[i] == "--no-jinja" {
                i += 1
            } else {
                result.push(args[i].clone());
                i += 1
            }
        }
        for (key, value) in [
            ("-c", self.context.to_string()),
            ("-ngl", self.gpu_layers.to_string()),
            ("-np", self.parallel.to_string()),
            ("-n", self.predict.to_string()),
            ("--temp", self.temperature.to_string()),
            ("--top-p", self.top_p.to_string()),
            ("--top-k", self.top_k.to_string()),
            ("--min-p", self.min_p.to_string()),
            ("-fa", if self.flash { "on" } else { "off" }.into()),
        ] {
            result.extend([key.into(), value]);
        }
        result.push(if self.jinja { "--jinja" } else { "--no-jinja" }.into());
        if self.mtp {
            result.extend([
                "--spec-type".into(),
                "draft-mtp".into(),
                "--spec-draft-n-max".into(),
                self.draft_max.to_string(),
                "--spec-draft-p-min".into(),
                self.draft_min.to_string(),
            ]);
        }
        Ok(result)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn managed_values_replace_without_losing_other_arguments() {
        let mut args = Config::default().args;
        args.extend(["--threads".into(), "8".into()]);
        let mut p = Parameters::read(&args);
        p.context = 65536;
        p.mtp = false;
        let updated = p.apply(&args).unwrap();
        assert_eq!(updated.iter().filter(|s| s.as_str() == "-c").count(), 1);
        assert!(!updated.contains(&"draft-mtp".into()));
        assert!(updated.windows(2).any(|w| w == ["--threads", "8"]));
        assert_eq!(Parameters::read(&updated).context, 65536);
    }
    #[test]
    fn invalid_parameters_rejected() {
        let mut p = Parameters::read(&Config::default().args);
        p.top_p = 1.1;
        assert!(p.apply(&[]).is_err());
        p.top_p = 0.9;
        p.context = 0;
        assert!(p.apply(&[]).is_err());
    }
}
