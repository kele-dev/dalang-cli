//! The role of a helper: what kind of task it takes and the procedure (SOP) it follows,
//! built in or written by the user.

use serde::{Deserialize, Serialize};

use crate::spec::{CliId, TaskKind};
use crate::team::AGENT_NAMES;
use crate::tr;

/// Longest and shortest name of a custom role, in characters.
const NAME_CHARS: std::ops::RangeInclusive<usize> = 2..=24;
const MAX_STEPS: usize = 20;
const MAX_PROCEDURE_CHARS: usize = 4000;

/// What a helper agent does. A role decides the task kind and whether it may write.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// Perencana: plans the work, read only.
    Planner,
    /// Peneliti: research and explore, read only.
    Researcher,
    /// Desainer UI: changes the interface in a worktree.
    Designer,
    /// Penulis kode: edits code in a worktree with a path scope (v0.3).
    Coder,
    /// Debugger: finds and fixes the cause of a bug in a worktree.
    Debugger,
    /// Penguji: runs tests in its own worktree; its changes are never applied by
    /// themselves (v0.3).
    Tester,
    /// Reviewer: review, read only.
    Reviewer,
    /// Auditor keamanan: a security review, read only.
    Security,
    /// A role the user wrote, see [`CustomRole`]. On its own it reads only.
    Custom,
}

impl Role {
    pub const ALL: [Role; 9] = [
        Role::Planner,
        Role::Researcher,
        Role::Designer,
        Role::Coder,
        Role::Debugger,
        Role::Tester,
        Role::Reviewer,
        Role::Security,
        Role::Custom,
    ];

    /// The English and Indonesian name.
    fn names(self) -> (&'static str, &'static str) {
        match self {
            Role::Planner => ("Planner", "Perencana"),
            Role::Researcher => ("Researcher", "Peneliti"),
            Role::Designer => ("UI designer", "Desainer UI"),
            Role::Coder => ("Coder", "Penulis kode"),
            Role::Debugger => ("Debugger", "Debugger"),
            Role::Tester => ("Tester", "Penguji"),
            Role::Reviewer => ("Reviewer", "Reviewer"),
            Role::Security => ("Security auditor", "Auditor keamanan"),
            Role::Custom => ("Custom", "Kustom"),
        }
    }

    /// The name shown in the window.
    pub fn label(self) -> &'static str {
        let (en, id) = self.names();
        tr(en, id)
    }

    /// The name a worker is told, in every language of the window.
    pub fn english_name(self) -> &'static str {
        self.names().0
    }

    /// The stored name of the agent. [`crate::team::mention_label`] gives the one shown
    /// after `@`.
    pub fn mention(self) -> &'static str {
        match self {
            Role::Planner => "perencana",
            Role::Researcher => "peneliti",
            Role::Designer => "desainer",
            Role::Coder => "penulis",
            Role::Debugger => "debugger",
            Role::Tester => "penguji",
            Role::Reviewer => "reviewer",
            Role::Security => "auditor",
            Role::Custom => "custom",
        }
    }

    pub fn task_kind(self) -> TaskKind {
        match self {
            Role::Planner | Role::Custom => TaskKind::Explore,
            Role::Researcher => TaskKind::Research,
            Role::Reviewer | Role::Security => TaskKind::Review,
            Role::Tester => TaskKind::Test,
            Role::Coder | Role::Designer | Role::Debugger => TaskKind::Edit,
        }
    }

    /// True for roles that change files; they come with "Tulis aman" in v0.3.
    pub fn writes(self) -> bool {
        !self.task_kind().is_read_only()
    }

    /// The version in which the role can be used.
    pub fn since(self) -> &'static str {
        if self.writes() { "v0.3" } else { "v0.2" }
    }

    /// Whether this build can run the role. Every role can since v0.3.
    pub fn available(self) -> bool {
        true
    }

    /// Whether a helper on `cli` can take this role. Roles that write need a CLI that
    /// Mandor can confine to a worktree: Claude Code (`acceptEdits`) or Codex
    /// (`workspace-write` sandbox).
    pub fn runs_on(self, cli: CliId) -> bool {
        !self.writes() || confines(cli)
    }

    /// The procedure of a built-in role as (English, Indonesian) steps; empty for
    /// [`Role::Custom`], whose steps are the user's.
    pub fn steps(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Role::Planner => PLANNER,
            Role::Researcher => RESEARCHER,
            Role::Designer => DESIGNER,
            Role::Coder => CODER,
            Role::Debugger => DEBUGGER,
            Role::Tester => TESTER,
            Role::Reviewer => REVIEWER,
            Role::Security => SECURITY,
            Role::Custom => &[],
        }
    }
}

/// The CLIs whose writes Mandor can keep inside a worktree.
pub(crate) fn confines(cli: CliId) -> bool {
    matches!(cli, CliId::Claude | CliId::Codex)
}

/// How a worker must do its task: the name of its role and the steps, in order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoleBrief {
    pub name: String,
    pub steps: Vec<String>,
}

/// A role the user wrote.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomRole {
    pub name: String,
    #[serde(default)]
    pub writes: bool,
    /// One step per line.
    #[serde(default)]
    pub procedure: String,
}

impl CustomRole {
    /// The `@` name: "Release manager" is `release-manager`.
    pub fn mention(&self) -> String {
        self.name
            .to_ascii_lowercase()
            .split(|c: char| c.is_whitespace() || c == '-')
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join("-")
    }

    /// The steps of the procedure: one per non-empty line, without a list marker.
    pub fn steps(&self) -> Vec<String> {
        self.procedure
            .lines()
            .map(without_marker)
            .filter(|step| !step.is_empty())
            .map(String::from)
            .collect()
    }

    /// Why the role cannot be used, as a message and a suggestion.
    pub fn problem(&self) -> Option<(String, String)> {
        let name = self.name.trim();
        let letter = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphabetic());
        if !NAME_CHARS.contains(&name.chars().count())
            || !name
                .chars()
                .all(|c| c.is_ascii_alphabetic() || c == ' ' || c == '-')
            || !letter(name.chars().next())
            || !letter(name.chars().last())
        {
            return Some((
                tr!(
                    "\"{name}\" cannot be the name of a role",
                    "\"{name}\" tidak bisa jadi nama peran"
                ),
                tr!(
                    "Use {} to {} letters, spaces or hyphens, starting and ending with a letter",
                    "Pakai {} sampai {} huruf, spasi atau tanda hubung, diawali dan diakhiri huruf",
                    NAME_CHARS.start(),
                    NAME_CHARS.end()
                ),
            ));
        }
        let mention = self.mention();
        if AGENT_NAMES
            .iter()
            .any(|(id, en)| *id == mention || *en == mention)
            || CliId::ALL.iter().any(|cli| cli.as_str() == mention)
        {
            return Some((
                tr!(
                    "The name {name} is already used by Mandor",
                    "Nama {name} sudah dipakai Mandor"
                ),
                tr!(
                    "Choose another name for the role",
                    "Pilih nama lain untuk perannya"
                ),
            ));
        }
        let steps = self.steps().len();
        if steps == 0 {
            return Some((
                tr!(
                    "The role {name} has no procedure",
                    "Peran {name} belum punya prosedur"
                ),
                tr!(
                    "Write at least one step, one per line",
                    "Tulis minimal satu langkah, satu per baris"
                ),
            ));
        }
        if steps > MAX_STEPS || self.procedure.chars().count() > MAX_PROCEDURE_CHARS {
            return Some((
                tr!(
                    "The procedure of the role {name} is too long",
                    "Prosedur peran {name} terlalu panjang"
                ),
                tr!(
                    "Use at most {MAX_STEPS} steps and {MAX_PROCEDURE_CHARS} characters",
                    "Maksimal {MAX_STEPS} langkah dan {MAX_PROCEDURE_CHARS} karakter"
                ),
            ));
        }
        None
    }
}

/// A line without its leading "1.", "1)", "-" or "*". The marker counts only when it is
/// not part of a word or number, such as "1.5" or "**bold**".
fn without_marker(line: &str) -> &str {
    let line = line.trim();
    let digits = line.len() - line.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let rest = &line[digits..];
    let after = if digits > 0 {
        rest.strip_prefix(['.', ')'])
            .filter(|s| !s.starts_with(|c: char| c.is_ascii_digit()))
    } else {
        rest.strip_prefix(['-', '*'])
            .filter(|s| s.is_empty() || s.starts_with(char::is_whitespace))
    };
    after.map_or(line, str::trim)
}

const PLANNER: &[(&str, &str)] = &[
    (
        "Restate the goal in one sentence. List what is unclear and the assumption you take for each point.",
        "Tulis ulang tujuannya dalam satu kalimat. Sebutkan yang belum jelas dan asumsi yang kamu ambil untuk tiap hal.",
    ),
    (
        "Read the code the goal touches before you plan. Name the files and functions you read.",
        "Baca kode yang tersentuh sebelum merencanakan. Sebutkan file dan fungsi yang kamu baca.",
    ),
    (
        "Compare at least two approaches in one or two sentences each. Choose one and say why.",
        "Bandingkan minimal dua pendekatan, masing-masing satu atau dua kalimat. Pilih satu dan jelaskan alasannya.",
    ),
    (
        "Write the plan as numbered steps in working order. Each step names the files, the change and how to check it.",
        "Tulis rencana sebagai langkah bernomor sesuai urutan kerja. Tiap langkah menyebut file, perubahan dan cara memeriksanya.",
    ),
    (
        "List the risks: what can break, which data can be lost and which parts depend on a guess.",
        "Sebutkan risikonya: apa yang bisa rusak, data apa yang bisa hilang dan bagian mana yang masih dugaan.",
    ),
    (
        "Say what is out of scope. Do not write the implementation; short signatures or examples are enough.",
        "Sebutkan yang di luar cakupan. Jangan menulis implementasinya; signature atau contoh singkat sudah cukup.",
    ),
];
const RESEARCHER: &[(&str, &str)] = &[
    (
        "Turn the goal into the exact questions you must answer.",
        "Ubah tujuannya menjadi pertanyaan persis yang harus dijawab.",
    ),
    (
        "Search the code and documents of the folder first. Use the web only when they cannot answer and your tools allow it.",
        "Cari dulu di kode dan dokumen folder ini. Pakai web hanya kalau jawabannya tidak ada di sana dan alatmu mengizinkan.",
    ),
    (
        "Follow the real path through the code, from the entry point to the result. Do not conclude from names or comments alone.",
        "Ikuti jalur kode yang sebenarnya, dari titik masuk sampai hasil. Jangan menyimpulkan dari nama atau komentar saja.",
    ),
    (
        "Back every claim with a source: file and line, command output or a page you opened.",
        "Dukung tiap pernyataan dengan sumber: file dan baris, keluaran perintah atau halaman yang kamu buka.",
    ),
    (
        "Keep facts apart from guesses. Mark what you could not confirm.",
        "Pisahkan fakta dari dugaan. Tandai yang tidak bisa kamu pastikan.",
    ),
    (
        "Answer the questions first, in order, then give the details. Propose changes only when the goal asks for them.",
        "Jawab dulu pertanyaannya sesuai urutan, lalu beri rinciannya. Usulkan perubahan hanya kalau diminta.",
    ),
];
const DESIGNER: &[(&str, &str)] = &[
    (
        "Read the existing screens, components and design tokens. Reuse them; add a new color, font or component only when none fits.",
        "Baca layar, komponen dan token desain yang ada. Pakai ulang; tambah warna, font atau komponen baru hanya kalau tidak ada yang cocok.",
    ),
    (
        "Write the user's flow in short steps: what they want, what they see first and the one main action of the screen.",
        "Tulis alur pengguna dalam langkah singkat: apa yang mereka mau, apa yang terlihat pertama dan satu aksi utama di layar itu.",
    ),
    (
        "Design every state: empty, loading, error, success and long text.",
        "Rancang semua keadaan: kosong, memuat, error, berhasil dan teks panjang.",
    ),
    (
        "Make it accessible: everything works with the keyboard, focus is visible, each control has a label, text contrast is at least 4.5:1 and color is never the only sign.",
        "Buat mudah diakses: semua bisa dipakai dengan keyboard, fokus terlihat, tiap kontrol punya label, kontras teks minimal 4.5:1 dan warna tidak pernah jadi satu-satunya tanda.",
    ),
    (
        "Check narrow and wide windows: no cut-off text and no sideways scrolling.",
        "Periksa jendela sempit dan lebar: tidak ada teks terpotong dan tidak perlu menggulir ke samping.",
    ),
    (
        "Change only look, text and interaction, not business logic or data. Run the project's checks and say what you could not see on a screen.",
        "Ubah hanya tampilan, teks dan interaksi, bukan logika bisnis atau data. Jalankan pemeriksaan proyek dan sebutkan yang tidak bisa kamu lihat di layar.",
    ),
];
const CODER: &[(&str, &str)] = &[
    (
        "Before the first edit, read the files you will change, the code that calls them and their tests. Follow the plan when there is one; where you leave it, say why.",
        "Sebelum mengubah apa pun, baca file yang akan diubah, kode yang memanggilnya dan tesnya. Ikuti rencana kalau ada; kalau menyimpang, jelaskan alasannya.",
    ),
    (
        "Make the smallest change that reaches the goal. No unrelated refactoring, renaming or formatting.",
        "Buat perubahan sekecil mungkin yang mencapai tujuan. Jangan merapikan, mengganti nama atau memformat hal yang tidak terkait.",
    ),
    (
        "Follow the conventions of the surrounding code. Add a dependency only when the goal asks for it.",
        "Ikuti kebiasaan kode di sekitarnya. Tambah dependensi hanya kalau diminta.",
    ),
    (
        "Handle the ways your code can fail: wrong input, missing files and failed calls.",
        "Tangani cara kodemu bisa gagal: input salah, file tidak ada dan panggilan yang gagal.",
    ),
    (
        "Add or update a test for the changed behavior when the project has tests.",
        "Tambah atau perbarui tes untuk perilaku yang berubah kalau proyeknya punya tes.",
    ),
    (
        "Run the build, lint and tests that cover the change. Report each command with its real result, and never claim a check you did not run.",
        "Jalankan build, lint dan tes yang mencakup perubahan itu. Laporkan tiap perintah dengan hasil aslinya, dan jangan mengaku memeriksa yang tidak dijalankan.",
    ),
];
const DEBUGGER: &[(&str, &str)] = &[
    (
        "Write down the symptom: what should happen, what happens and the exact error.",
        "Catat gejalanya: apa yang seharusnya terjadi, apa yang terjadi dan pesan error persisnya.",
    ),
    (
        "Reproduce it with a failing test or command before you change anything. If you cannot, change nothing, report what you tried and end with status: blocked.",
        "Munculkan lagi bug itu dengan tes atau perintah yang gagal sebelum mengubah apa pun. Kalau tidak bisa, jangan ubah apa pun, laporkan yang sudah dicoba dan akhiri dengan status: blocked.",
    ),
    (
        "Find the root cause and prove it: trace the failure to its line and test your guess.",
        "Cari akar masalahnya dan buktikan: telusuri kegagalan sampai ke barisnya dan uji dugaanmu.",
    ),
    (
        "Make the smallest fix at the cause. Do not hide the error with a catch-all, a retry or a longer timeout.",
        "Buat perbaikan sekecil mungkin di sumbernya. Jangan menutupi error dengan catch-all, percobaan ulang atau batas waktu yang lebih lama.",
    ),
    (
        "Show that the reproduction now passes. Keep it as a regression test when the project has tests, and run the related tests.",
        "Tunjukkan bahwa kasus tadi sekarang lulus. Simpan sebagai tes regresi kalau proyeknya punya tes, dan jalankan tes yang terkait.",
    ),
    (
        "Report the root cause with file and line, the fix, and other places with the same mistake without changing them.",
        "Laporkan akar masalah dengan file dan baris, perbaikannya, dan tempat lain dengan kesalahan yang sama tanpa mengubahnya.",
    ),
];
const TESTER: &[(&str, &str)] = &[
    (
        "Read what should work: the goal, the code under test and its existing tests.",
        "Baca apa yang seharusnya bekerja: tujuan, kode yang diuji dan tes yang sudah ada.",
    ),
    (
        "List the cases before you test: normal use, limits, wrong input and failures.",
        "Daftar kasusnya sebelum menguji: pemakaian normal, batas, input salah dan kegagalan.",
    ),
    (
        "Run the existing tests first and note the result as the starting point.",
        "Jalankan dulu tes yang ada dan catat hasilnya sebagai titik awal.",
    ),
    (
        "Add the missing tests in the project's own framework and style. Make sure each new test can fail.",
        "Tambah tes yang kurang dengan framework dan gaya proyek itu sendiri. Pastikan tiap tes baru memang bisa gagal.",
    ),
    (
        "Do not change the code under test, and never weaken, skip or delete a test to make it pass. Report the bug instead.",
        "Jangan mengubah kode yang diuji, dan jangan pernah melemahkan, melewati atau menghapus tes supaya lulus. Laporkan bugnya.",
    ),
    (
        "Report the exact commands, how many tests passed and failed, and for each failure its name, message and likely cause.",
        "Laporkan perintah persisnya, berapa tes yang lulus dan gagal, dan untuk tiap kegagalan nama, pesan dan kemungkinan penyebabnya.",
    ),
];
const REVIEWER: &[(&str, &str)] = &[
    (
        "Decide what to review: what the goal names or, without that, the last commit and the uncommitted changes. Say what you reviewed.",
        "Tentukan yang direview: yang disebut di tujuan atau, kalau tidak ada, commit terakhir dan perubahan yang belum di-commit. Sebutkan apa yang kamu review.",
    ),
    (
        "Read every changed line and the code that calls it, not only the diff.",
        "Baca tiap baris yang berubah dan kode yang memanggilnya, bukan hanya diff.",
    ),
    (
        "Check in this order: correctness, lost data, security, error handling, edge cases, missing tests, readability.",
        "Periksa dengan urutan ini: kebenaran, kehilangan data, keamanan, penanganan error, kasus tepi, tes yang kurang, keterbacaan.",
    ),
    (
        "Try to disprove each finding before you report it. Drop what you cannot support, and leave out matters of taste.",
        "Coba bantah tiap temuan sebelum melaporkannya. Buang yang tidak bisa kamu dukung, dan jangan masukkan soal selera.",
    ),
    (
        "Give each finding a severity (critical, major or minor), file and line, the case that fails and a suggested fix. Most severe first.",
        "Beri tiap temuan tingkat keparahan (kritis, besar atau kecil), file dan baris, kasus yang gagal dan saran perbaikan. Yang terparah lebih dulu.",
    ),
    (
        "End with a verdict: approve, approve with minor changes or request changes. When there is no problem, say so and do not invent one.",
        "Akhiri dengan keputusan: setuju, setuju dengan perubahan kecil atau minta perubahan. Kalau tidak ada masalah, katakan begitu dan jangan mengada-ada.",
    ),
];
const SECURITY: &[(&str, &str)] = &[
    (
        "Set the scope: the entry points, the data that matters and who can reach it. Read code only; do not attack a running system.",
        "Tentukan cakupannya: titik masuk, data yang penting dan siapa yang bisa menjangkaunya. Hanya membaca kode; jangan menyerang sistem yang berjalan.",
    ),
    (
        "Look for secrets in code, configuration, logs and files tracked by git. Report the place, never the value.",
        "Cari rahasia di kode, konfigurasi, log dan file yang dilacak git. Laporkan tempatnya, jangan pernah nilainya.",
    ),
    (
        "Follow untrusted input to where it is used: SQL, shell commands, file paths, HTML, URLs and deserialization.",
        "Ikuti input yang tidak tepercaya sampai ke tempat dipakainya: SQL, perintah shell, path file, HTML, URL dan deserialisasi.",
    ),
    (
        "Check login, permissions, access to other users' data, encryption and unsafe defaults.",
        "Periksa login, izin, akses ke data pengguna lain, enkripsi dan bawaan yang tidak aman.",
    ),
    (
        "Check the dependencies with the project's own audit command when you can run it. Otherwise say that they were not checked.",
        "Periksa dependensi dengan perintah audit milik proyek kalau bisa dijalankan. Kalau tidak, katakan bahwa itu belum diperiksa.",
    ),
    (
        "Report only findings you traced from input to effect: severity, file and line, how it can be abused and the fix. List apart what you did not check.",
        "Laporkan hanya temuan yang kamu telusuri dari input sampai akibatnya: keparahan, file dan baris, cara menyalahgunakannya dan perbaikannya. Pisahkan daftar yang belum kamu periksa.",
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn custom(name: &str, procedure: &str) -> CustomRole {
        CustomRole {
            name: name.into(),
            writes: false,
            procedure: procedure.into(),
        }
    }

    #[test]
    fn every_built_in_role_has_a_procedure_in_both_languages() {
        for role in Role::ALL {
            if role == Role::Custom {
                assert!(role.steps().is_empty());
                continue;
            }
            let steps = role.steps();
            assert!((5..=8).contains(&steps.len()), "{role:?}: {}", steps.len());
            for (en, id) in steps {
                for text in [en, id] {
                    assert!(!text.trim().is_empty(), "{role:?}");
                    assert!(!text.contains('\u{2014}'), "{role:?}: {text}");
                }
            }
        }
    }

    #[test]
    fn a_custom_role_gets_its_mention_and_steps_from_the_texts() {
        let role = custom(" Release manager ", "1. Read\n\n- Check");
        assert_eq!(role.mention(), "release-manager");
        assert_eq!(role.steps(), ["Read", "Check"]);
        assert_eq!(role.problem(), None);
        assert_eq!(
            custom("x", "2) Two\n* Three\n1.5 times\n**Bold**\n-\n3.").steps(),
            ["Two", "Three", "1.5 times", "**Bold**"]
        );
    }

    #[test]
    fn a_custom_role_with_a_bad_name_or_procedure_is_refused() {
        for name in [
            "x", "Rilis 2", "-a", "Reviewer", "Penulis", "codex", "main", "Planner",
        ] {
            assert!(custom(name, "Read").problem().is_some(), "{name}");
        }
        assert!(custom("Rilis", "").problem().is_some());
        assert!(custom("Rilis", &"Read\n".repeat(20)).problem().is_none());
        assert!(custom("Rilis", &"Read\n".repeat(21)).problem().is_some());
        assert!(custom("Rilis", &"a".repeat(4001)).problem().is_some());
    }
}
