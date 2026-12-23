#[derive(Debug, Clone, PartialEq)]

pub enum EventsFailed {
    /// Generall Errors
    Failed(String),
    FailedCmd(String),
    FailedFs(String),
    FailedPath(String),
    Tailscale(String),
    SerdeJson(String),
    Fs(String),
    Lsblk(String),
    ReadSymLink(String),
    FalseDeviceType,

    /// Utils
    /// utils/Git.rs
    GitClone(String),
    GitInit(String),
    GitFetch(String),
    GitRemote(String),
    GitNoRemote,
    GitCheck(String),
    GitRevParse(String),
    GitRevParseNotMatching,
    GitRemoteCheck(String),
    GitRemoteCheckNotMatching,
    GitPull(String),
    GitCheckoutCreate(String),
    GitMerge(String),
    GitAdd(String),
    GitDiffShow(String),
    GitDiffCheck(String),
    GitCommit(String),
    GitReset(String),
    GitPush(String),
    GitHubRequest(String),
    GitForgejoRequest(String),
    GitLabRequest(String),

    /// utils/Check.rs
    CheckNix(String),

    /// utils/Colmena.rs
    ColmenaApply(String),

    /// utils/Config.rs
    ConfigCreateDir(String),
    ConfigGenBasic(String),
    ConfigSave(String),

    /// Installer
    /// installer/Ping.rs
    Ping(String),
    PingSsh(String),

    /// installer/Deploy.rs
    NixBuild(String),
    NixCopy(String),
    CreateProfile(String),
    PrepSys(String),
    ActivateSys(String),
    ActivateBootloader(String),
    RebootSys(String),

    /// installer/Drives.rs
    PartEfi(String),
    PartRoot(String),
    FormatEfi(String),
    FormatRoot(String),
    CreateBootDir(String),
    MountBoot(String),
    MountRoot(String),

    /// installer/Helper.rs
    GetHardware(String),
    GetDrives(String),

    /// Prolyxena
    Prolyxena(String),

    /// Template
    Template,
}

#[derive(Debug, Clone, PartialEq)]

pub enum Events {
    /// Utils
    /// utils/Git.rs
    RunGitCommit,
    RunGitCheckout,
    RunGitCheckoutCreate,
    RunGitMerge,
    RunGitPr,
    RunGitRollback,
    RunGitReset,
    RunGitPush,

    OkGitCommit,
    OkGitCheckout,
    OkGitCheckoutCreate,
    OkGitMerge,
    OkGitPr,
    OkGitRollback,
    OkGitReset,
    OkGitPush,

    /// utils/Check.rs
    RunCheckNix,

    OkCheckNix,

    /// utils/Colmena.rs
    RunColmenaApply,

    OkColmenaApply,

    /// utils/Config.rs
    RunConfigCreateDir,
    RunConfigGenBasic,
    RunConfigWrite,

    OkConfigCreateDir,
    OkConfigGenBasic,
    OkConfigWrite,

    /// Installer
    /// installer/Core.rs
    RunRemoteIntegration,
    RunRemotePrepFs,
    RunRemoteInstall,
    RunRemoteInstallCleanup,

    OkRemoteIntegration,
    OkRemotePrepFs,
    OkRemoteInstall,
    OkRemoteInstallCleanup,

    /// installer/Ping.rs
    RunPing,
    RunPingSsh,

    OkPing,
    OkPingSsh,

    /// installer/Deploy.rs
    RunNixBuild,
    RunNixCopy,
    RunCreateProfile,
    RunPrepSys,
    RunActivateSys,
    RunActivateBootloader,
    RunRebootSys,

    OkNixBuild,
    OkNixCopy,
    OkCreateProfile,
    OkPrepSys,
    OkActivateSys,
    OkActivateBootloader,
    OkRebootSys,

    /// installer/Drives.rs
    RunPartEfi,
    RunPartRoot,
    RunFormatEfi,
    RunFormatRoot,
    RunCreateBootDir,
    RunMountBoot,
    RunMountRoot,

    OkPartEfi,
    OkPartRoot,
    OkFormatEfi,
    OkFormatRoot,
    OkCreateBootDir,
    OkMountBoot,
    OkMountRoot,

    /// installer/Helper.rs
    RunGetHardware,
    RunGetDrives,

    OkGetHardware,
    OkGetDrives,
}
