use botyris::{
    decoder::decode_byr,
    encoder::{encode_png, read_header},
    Error,
};
use clap::{Parser, Subcommand};
use owo_colors::OwoColorize;
use std::{
    io::{self, IsTerminal, Write},
    path::{Path, PathBuf},
    process::ExitCode,
};

#[derive(Debug, Parser)]
#[command(
    name = "byr",
    version,
    about = "Кодировщик и декодировщик спектральных изображений botyris"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Конвертировать PNG в BYR.
    Encode {
        input: PathBuf,
        output: PathBuf,
        /// Пароль для AEAD-шифрования payload (учтите, что аргументы видны в списке процессов).
        #[arg(long)]
        password: Option<String>,
        /// Глубина каналов: 4 или 5 бит (по умолчанию 4).
        #[arg(long, value_parser = clap::value_parser!(u8).range(4..=5), default_value_t = 4)]
        depth: u8,
    },
    /// Конвертировать BYR в PNG.
    Decode {
        input: PathBuf,
        output: PathBuf,
        /// Пароль; при отсутствии будет проверена BYR_PASSWORD, затем пароль запрашивается интерактивно.
        #[arg(long)]
        password: Option<String>,
    },
    /// Показать метаданные BYR.
    Info { file: PathBuf },
}

fn run_command(command: Command) -> botyris::Result<()> {
    match command {
        Command::Encode {
            input,
            output,
            password,
            depth,
        } => {
            let password = password.or_else(|| std::env::var("BYR_PASSWORD").ok());
            encode_png(input, output, depth, password.as_deref())?;
            println!("{}", "✓ Изображение успешно закодировано".green().bold());
        }
        Command::Decode {
            input,
            output,
            password,
        } => {
            let header = read_header(&input)?;
            let password = password.or_else(|| std::env::var("BYR_PASSWORD").ok());
            let prompted_password;
            let password = if header.encrypted && password.is_none() {
                prompted_password = rpassword::prompt_password("Пароль: ")?;
                Some(prompted_password.as_str())
            } else {
                password.as_deref()
            };
            decode_byr(input, output, password)?;
            println!("{}", "✓ Изображение успешно декодировано".green().bold());
        }
        Command::Info { file } => print_info(&file)?,
    }
    Ok(())
}

fn print_info(file: &Path) -> botyris::Result<()> {
    let header = read_header(file)?;
    println!("{}", "Информация о файле botyris".cyan().bold());
    println!("  Версия: {}", header.version);
    println!("  Размер: {} × {}", header.width, header.height);
    println!("  Глубина каналов: {} бит", header.depth);
    println!(
        "  Payload: {}",
        if header.encrypted {
            "зашифрован".red().to_string()
        } else {
            "не зашифрован".green().to_string()
        }
    );
    println!("  Ожидаемый размер payload: {} байт", header.payload_len()?);
    Ok(())
}

fn prompt_line(prompt: &str) -> io::Result<Option<String>> {
    print!("{prompt}");
    io::stdout().flush()?;
    let mut value = String::new();
    if io::stdin().read_line(&mut value)? == 0 {
        return Ok(None);
    }
    Ok(Some(value.trim().to_owned()))
}

fn required_path(label: &str) -> io::Result<Option<PathBuf>> {
    loop {
        match prompt_line(&format!("  {label}: "))? {
            None => return Ok(None),
            Some(value) if value.eq_ignore_ascii_case("q") => return Ok(None),
            Some(value) if value.is_empty() => {
                println!("  {} Введите путь (или q для возврата).", "!".yellow())
            }
            Some(value) => return Ok(Some(PathBuf::from(value))),
        }
    }
}

fn interactive_encode() -> Result<(), Box<dyn std::error::Error>> {
    println!("\n{}", "ЗАКОДИРОВАТЬ PNG → BYR".bright_cyan().bold());
    println!("  Исходное изображение будет сохранено в компактный формат BYR.\n");
    let Some(input) = required_path("PNG-файл")? else {
        return Ok(());
    };
    let Some(output) = required_path("Выходной BYR-файл")? else {
        return Ok(());
    };

    let depth = loop {
        match prompt_line("  Глубина каналов [4/5, по умолчанию 4]: ")? {
            None => return Ok(()),
            Some(value) if value.eq_ignore_ascii_case("q") => return Ok(()),
            Some(value) if value.is_empty() || value == "4" => break 4,
            Some(value) if value == "5" => break 5,
            Some(_) => println!("  {} Выберите глубину 4 или 5.", "!".yellow()),
        }
    };

    let encrypt = loop {
        match prompt_line("  Зашифровать паролем? [д/н, по умолчанию н]: ")? {
            None => return Ok(()),
            Some(value) if value.eq_ignore_ascii_case("q") => return Ok(()),
            Some(value)
                if value.is_empty()
                    || value.eq_ignore_ascii_case("н")
                    || value.eq_ignore_ascii_case("n") =>
            {
                break false
            }
            Some(value)
                if value.eq_ignore_ascii_case("д") || value.eq_ignore_ascii_case("y") =>
            {
                break true
            }
            Some(_) => println!(
                "  {} Ответьте «д» или «н» (либо q для возврата).",
                "!".yellow()
            ),
        }
    };
    let password = if encrypt {
        let password = rpassword::prompt_password("  Пароль (ввод скрыт): ")?;
        if password.is_empty() {
            println!(
                "  {} Пароль не может быть пустым; операция отменена.",
                "!".yellow()
            );
            return Ok(());
        }
        Some(password)
    } else {
        None
    };
    encode_png(input, output, depth, password.as_deref())?;
    println!("\n  {} BYR-файл успешно создан.", "✓".green().bold());
    Ok(())
}

fn interactive_decode() -> Result<(), Box<dyn std::error::Error>> {
    println!("\n{}", "ДЕКОДИРОВАТЬ BYR → PNG".bright_cyan().bold());
    let Some(input) = required_path("BYR-файл")? else {
        return Ok(());
    };
    let Some(output) = required_path("Выходной PNG-файл")? else {
        return Ok(());
    };
    let header = read_header(&input)?;
    let password = if header.encrypted {
        match std::env::var("BYR_PASSWORD") {
            Ok(password) => Some(password),
            Err(_) => Some(rpassword::prompt_password(
                "  Файл зашифрован. Пароль (ввод скрыт): ",
            )?),
        }
    } else {
        None
    };
    decode_byr(input, output, password.as_deref())?;
    println!("\n  {} PNG-файл успешно восстановлен.", "✓".green().bold());
    Ok(())
}

fn interactive_info() -> Result<(), Box<dyn std::error::Error>> {
    println!("\n{}", "ИНФОРМАЦИЯ О ФАЙЛЕ".bright_cyan().bold());
    let Some(file) = required_path("BYR-файл")? else {
        return Ok(());
    };
    print_info(&file)?;
    Ok(())
}

fn interactive_menu() -> io::Result<()> {
    loop {
        println!(
            "\n{}",
            "╭──────────────────────────────────────────────╮".bright_blue()
        );
        println!(
            "{}",
            "│                 BOTYRIS  🌈                  │"
                .bright_blue()
                .bold()
        );
        println!(
            "{}",
            "│      Спектральные изображения • BYR          │".bright_blue()
        );
        println!(
            "{}",
            "├──────────────────────────────────────────────┤".bright_blue()
        );
        println!(
            "{}",
            "│  1  Кодировать PNG в BYR                     │".bright_blue()
        );
        println!(
            "{}",
            "│  2  Декодировать BYR в PNG                   │".bright_blue()
        );
        println!(
            "{}",
            "│  3  Информация о BYR-файле                   │".bright_blue()
        );
        println!("{}", "│  0  Выход                                    │".bright_blue());
        println!(
            "{}",
            "╰──────────────────────────────────────────────╯".bright_blue()
        );
        let choice = match prompt_line(&format!(
            "{} ",
            "Выберите действие ›".bright_cyan().bold()
        ))? {
            Some(choice) => choice,
            None => break,
        };
        let result = match choice.as_str() {
            "1" => interactive_encode().map_err(|error| error.to_string()),
            "2" => interactive_decode().map_err(|error| error.to_string()),
            "3" => interactive_info().map_err(|error| error.to_string()),
            "0" | "q" | "Q" => break,
            _ => {
                println!("\n  {} Неизвестный пункт меню.", "!".yellow().bold());
                continue;
            }
        };
        if let Err(error) = result {
            println!("\n  {} {}", "Ошибка:".red().bold(), error);
        }
        if prompt_line(&format!(
            "\n{}",
            "Нажмите Enter, чтобы вернуться в меню…".dimmed()
        ))?
        .is_none()
        {
            break;
        }
    }
    println!("\n{}", "До встречи! 👋".bright_cyan());
    Ok(())
}

fn run() -> botyris::Result<()> {
    run_command(Cli::parse().command)
}

fn main() -> ExitCode {
    if std::env::args_os().len() == 1 && io::stdin().is_terminal() && io::stdout().is_terminal() {
        return match interactive_menu() {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("{} {}", "Ошибка:".red().bold(), error);
                ExitCode::FAILURE
            }
        };
    }

    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            if matches!(&error, Error::AuthenticationFailed) {
                eprintln!("{}", error.to_string().red().bold());
            } else {
                let message = match &error {
                    Error::PasswordRequired => {
                        "Для этого файла требуется пароль. Используйте --password, BYR_PASSWORD или интерактивный ввод."
                            .to_owned()
                    },
                    _ => error.to_string(),
                };
                eprintln!("{} {}", "Ошибка:".red().bold(), message);
            }
            ExitCode::FAILURE
        }
    }
}
