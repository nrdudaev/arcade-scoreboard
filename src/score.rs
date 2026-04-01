pub struct Score<'a> {
	name: &'a str,
	score: i64,
}

impl<'a> Score<'a> {
	pub fn new(name: &'a str, score: i64) -> Self {
		Score {
			name: name,
			score: score,
		}
	}
}