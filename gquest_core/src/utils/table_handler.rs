use std::{collections::VecDeque, fmt::Display, vec};
use tabled::{Table, builder::Builder, settings::Style};

use crate::utils::SaveOutput;

/// Enum used to specify the options to use when creating a [QueryTable]
#[derive(Debug, Clone)]
pub enum QueryTableOptions {
    /// The [QueryTable] will store and display all values
    Full,
    /// The [QueryTable] will only store the first and last specified added rows, use this when there is too much data to display
    Partial {
        /// The number of first rows to display
        first_rows_count: usize,
        /// The number of last rows to display
        last_rows_count: usize,
    },
}

impl QueryTableOptions {
    fn add_line(&self, data: &mut TableData, row: Vec<String>) {
        match self {
            QueryTableOptions::Full => {
                data.first_lines.push(row);
            }
            QueryTableOptions::Partial {
                first_rows_count,
                last_rows_count,
            } => {
                if data.first_lines.len() <= *first_rows_count {
                    data.first_lines.push(row);
                } else {
                    if data.last_lines.len() == *last_rows_count {
                        data.has_overflown = true;
                        // Forget oldest line
                        data.last_lines.pop_front();
                    }
                    if *last_rows_count != 0 {
                        data.last_lines.push_back(row);
                    }
                }
            }
        }
    }

    fn build(&self, data: &TableData, builder: &mut Builder) {
        for line in &data.first_lines {
            builder.push_record(line.clone());
        }
        if let QueryTableOptions::Partial {
            first_rows_count: _,
            last_rows_count: _,
        } = self
        {
            if data.has_overflown {
                builder.push_record((0..builder.count_columns()).map(|_| String::from("...")));
            }

            for line in &data.last_lines {
                builder.push_record(line.clone());
            }
        }
    }
}

#[derive(Default)]
/// Used to store data when creating a partial query table
struct TableData {
    /// Checks if the max first rows was reached so that we can display `...` in the table  
    has_overflown: bool,
    /// The first lines to store in the table
    first_lines: Vec<Vec<String>>,
    /// The last lines to store in the table
    last_lines: VecDeque<Vec<String>>,
}

/// Struct representing a stylized table that can be used to store and display informations in a clean way
pub struct QueryTable {
    curr_index: Option<usize>,
    table_data: TableData,
    header_added: bool,
    mode: QueryTableOptions,
}

impl QueryTable {
    /// Creates a new [`QueryTable`] with the given header.
    pub fn new<T: Into<String> + Clone>(
        header: Vec<T>,
        with_id: bool,
        mode: QueryTableOptions,
    ) -> Self {
        let mut res = Self::new_no_header(with_id, mode);

        res.push_line(header);

        res
    }

    /// Creates a new empty [`QueryTable`] where the first added line will be considered as the header.
    pub fn new_no_header(with_id: bool, mode: QueryTableOptions) -> Self {
        Self {
            curr_index: with_id.then_some(0),
            table_data: TableData::default(),
            header_added: false,
            mode,
        }
    }

    pub fn to_plaintext(&self) -> String {
        let nb_cols = self.get_nb_cols();

        if !self.header_added {
            // Return Empty table
            return String::from(r"No values");
        }

        let mut res = String::new();

        for line in &self.table_data.first_lines {
            for value in line {
                res.push_str(&format!("{value} "));
            }
            res.pop();
            res.push('\n');
        }

        if self.table_data.has_overflown {
            for _ in 0..nb_cols {
                res.push_str("... ");
            }
            res.pop();
            res.push('\n');
        }

        for line in &self.table_data.last_lines {
            for value in line {
                res.push_str(&format!("{value} "));
            }
            res.pop();
            res.push('\n');
        }
        // remove last '\n'
        res.pop();

        res
    }

    /// Turns the current table into a valid markdown table.
    pub fn to_markdown(&self) -> String {
        if !self.header_added {
            // Return Empty table
            return String::from(
                r"| Empty table |
|-------------|
|      /      |",
            );
        }

        let nb_cols = self.get_nb_cols();

        let mut md = String::from("");
        let mut final_table: Vec<Vec<String>> = Vec::new();

        let mut max_size = [0].repeat(nb_cols);

        final_table.push(
            self.table_data
                .first_lines
                .first()
                .expect("present")
                .iter()
                .enumerate()
                .map(|(i, headers)| {
                    max_size[i] = max_size[i].max(headers.len() + 4);
                    format!("**{headers}**")
                })
                .collect(),
        );

        // Find maximum string len inside table to format it
        for (id, line) in self.table_data.first_lines.iter().skip(1).enumerate() {
            final_table.push(Vec::new());
            line.iter().enumerate().for_each(|(i, x)| {
                let sanitized = sanitize_markdown(x);
                max_size[i] = max_size[i].max(sanitized.len());
                final_table[id + 1].push(sanitized.to_string());
            });
        }

        if self.table_data.has_overflown {
            let dots = String::from("...");
            final_table.push((0..nb_cols).map(|_| dots.clone()).collect());

            max_size.iter_mut().for_each(|max| {
                *max = (*max).max(dots.len());
            });
        }

        for line in &self.table_data.last_lines {
            final_table.push(Vec::new());
            line.iter().enumerate().for_each(|(i, x)| {
                let sanitized = sanitize_markdown(x);
                max_size[i] = max_size[i].max(sanitized.len());
                final_table
                    .last_mut()
                    .expect("one line added")
                    .push(sanitized.to_string());
            });
        }

        let mut final_table_it = final_table.into_iter();

        md.push_str(&to_markdown_row(
            &final_table_it.next().expect("present"),
            &max_size,
        ));

        let header_line: Vec<String> = (0..nb_cols).map(|i| "-".repeat(max_size[i])).collect();

        md.push_str(&to_markdown_row(&header_line, &max_size));
        for line in final_table_it {
            md.push_str(&to_markdown_row(&line, &max_size));
        }

        md
    }

    /// Turns the current table into a valid latex table
    /// (also sanitizes the data to prevent any problems).
    pub fn to_latex(&self) -> String {
        if !self.header_added {
            // Return Empty table
            return String::from(
                r"\begin{table}[]
\begin{tabular}{|l|}
\hline
\textbf{Empty table}    \\ \hline
\multicolumn{1}{|c|}{/} \\ \hline
\end{tabular}
\end{table}",
            );
        }

        let nb_cols = self.get_nb_cols();

        let mut tex = String::from("\\begin{table}[]\n\\begin{tabular}{|");
        tex.push_str("l|".repeat(nb_cols).as_str());
        tex.push_str("}\n\\hline\n");

        let mut sanitized_table = Vec::new();

        // Find maximum string len inside table to format it
        let max_size = {
            let mut max = [0].repeat(nb_cols);
            for (id, line) in self.table_data.first_lines.iter().enumerate() {
                sanitized_table.push(Vec::new());

                line.iter().enumerate().for_each(|(i, x)| {
                    let sanitized_val = sanitize_latex(x, id == 0);
                    max[i] = max[i].max(sanitized_val.len());
                    sanitized_table[id].push(sanitized_val);
                });
            }

            if self.table_data.has_overflown {
                let dots = String::from("$\\cdots$");
                sanitized_table.push((0..nb_cols).map(|_| dots.clone()).collect());
                max.iter_mut().for_each(|max| {
                    *max = (*max).max(dots.len());
                });
            }

            for line in &self.table_data.last_lines {
                sanitized_table.push(Vec::new());
                line.iter().enumerate().for_each(|(i, x)| {
                    let sanitized_val = sanitize_latex(x, false);
                    max[i] = max[i].max(sanitized_val.len());
                    sanitized_table
                        .last_mut()
                        .expect("one line added")
                        .push(sanitized_val);
                });
            }
            max
        };

        for line in &sanitized_table {
            tex.push_str(&to_latex_row(line, &max_size));
        }

        tex.push_str("\\end{tabular}\n\\end{table}");
        tex
    }

    fn get_nb_cols(&self) -> usize {
        self.table_data
            .first_lines
            .first()
            .expect("header present")
            .len()
    }

    fn build_table(&self) -> Table {
        let mut builder = Builder::default();
        if !self.header_added {
            builder.push_record(vec!["Empty table"]);
        }
        if self.table_data.first_lines.is_empty() && self.table_data.last_lines.is_empty() {
            builder.push_record(vec!["     /     "]);
        }
        self.mode.build(&self.table_data, &mut builder);

        builder.build()
    }
}

fn sanitize_latex(value: &str, bold: bool) -> String {
    let mut san_value = String::new();

    value.chars().for_each(|c| {
        let c_str = c.to_string();
        san_value.push_str(match &c {
            '_' => "\\_",
            '%' => "\\%",
            '{' => "\\{",
            '}' => "\\}",
            '$' => "\\$",
            '\\' => "\\textbackslash{}",
            '^' => "\\textasciicircum{}",
            '~' => "\\textasciitilde{}",
            _ => &c_str,
        });
    });

    if bold {
        format!("\\textbf{{{san_value}}}")
    } else {
        san_value
    }
}

fn to_latex_row(line: &[String], fill_len: &[usize]) -> String {
    let mut latex_line = String::new();
    for (i, val) in line.iter().enumerate().take(line.len() - 1) {
        latex_line.push_str(&format!(
            "{:}{} & ",
            val,
            " ".repeat(fill_len[i] - val.len())
        ));
    }
    let last_line = line.last().expect("one line");
    latex_line.push_str(&format!(
        "{:}{} \\\\ \\hline\n",
        last_line,
        " ".repeat(fill_len.last().expect("at least one val") - last_line.len())
    ));

    latex_line
}

fn sanitize_markdown(value: &str) -> String {
    let mut san_value = String::new();

    value.chars().for_each(|c| {
        let c_str = c.to_string();
        san_value.push_str(match &c {
            '\\' => "\\\\",
            '|' => "\\|",
            '_' => "\\_",
            _ => &c_str,
        });
    });

    san_value
}

fn to_markdown_row(line: &[String], fill_len: &[usize]) -> String {
    let mut md_line = String::new();
    if line.len() == 1 {
    } else {
        md_line.push_str("| ");
        for (i, val) in line.iter().enumerate() {
            md_line.push_str(&format!(
                "{:}{} | ",
                val,
                " ".repeat(fill_len[i] - val.len())
            ));
        }
        md_line.pop();
        md_line.push('\n');
    }

    md_line
}

impl SaveOutput for QueryTable {
    /// Push the given lines in the table, while respecting the options of the table
    fn push_line<T: Into<String> + Clone>(&mut self, values: Vec<T>) {
        let mut values_indexed = if !self.header_added {
            self.header_added = true;
            if self.curr_index.is_some() {
                vec![String::from("i")]
            } else {
                Vec::new()
            }
        } else if let Some(curr_id) = self.curr_index.as_mut() {
            *curr_id += 1;
            vec![(*curr_id - 1).to_string()]
        } else {
            Vec::new()
        };

        values_indexed.append(&mut to_vec_string(values));
        self.mode.add_line(&mut self.table_data, values_indexed);
    }
}

fn to_vec_string<T: Into<String> + Clone>(vec: Vec<T>) -> Vec<String> {
    let mut res = Vec::new();

    for value in vec {
        res.push(value.into());
    }

    res
}

impl Display for QueryTable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", {
            let mut t = self.build_table();
            t.with(Style::rounded());
            t.to_string()
        })
    }
}
