using System;
using System.Diagnostics;
using System.Drawing;
using System.IO;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Threading;
using System.Windows.Forms;
using Microsoft.Win32;

[assembly: AssemblyTitle("MailCopier-Setup")]
[assembly: AssemblyDescription("Instalador de MailCopier")]
[assembly: AssemblyCompany("@artistaproducer")]
[assembly: AssemblyProduct("MailCopier Setup")]
[assembly: AssemblyCopyright("2026")]
[assembly: AssemblyVersion("1.2.3.0")]
[assembly: AssemblyFileVersion("1.2.3.0")]

namespace MailCopierSetup
{
    static class Program
    {
        [STAThread]
        static void Main()
        {
            Application.EnableVisualStyles();
            Application.SetCompatibleTextRenderingDefault(false);
            Application.Run(new SetupForm());
        }
    }

    sealed class SetupForm : Form
    {
        const string AppName = "MailCopier";
        const string AppVersion = "1.2.3";
        const string Publisher = "@artistaproducer";
        const string Website = "https://dsorak.com";
        const string MailtoProgId = "MailCopier.mailto";
        const int ShcneAssocChanged = 0x08000000;
        const uint ShcnfFlush = 0x1000;

        Label statusLabel;
        Label recommendationLabel;
        Label pathValueLabel;
        ProgressBar progressBar;
        RichTextBox logBox;
        Button installButton;
        Button closeButton;
        Panel footerPanel;
        Panel suggestionPanel;
        readonly string installDirectory;
        bool isReinstallMode;
        bool isInstalling;

        [DllImport("shell32.dll")]
        static extern void SHChangeNotify(int wEventId, uint uFlags, IntPtr dwItem1, IntPtr dwItem2);

        public SetupForm()
        {
            installDirectory = GetInstallDirectory();
            isReinstallMode = DetectExistingInstall();
            Text = AppName + " - Instalador";
            StartPosition = FormStartPosition.CenterScreen;
            FormBorderStyle = FormBorderStyle.FixedDialog;
            MaximizeBox = false;
            MinimizeBox = false;
            AutoScaleMode = AutoScaleMode.Dpi;
            ClientSize = new Size(600, 520);
            Font = new Font("Segoe UI", 9f);

            Icon formIcon = LoadIconResource("icon.ico");
            if (formIcon != null)
                Icon = formIcon;

            InitializeUi();
        }

        void InitializeUi()
        {
            var logo = new PictureBox();
            logo.Location = new Point(20, 18);
            logo.Size = new Size(52, 52);
            logo.SizeMode = PictureBoxSizeMode.Zoom;
            logo.Image = LoadImageResource("icon.png");

            var titleLabel = new Label();
            titleLabel.Text = "MailCopier";
            titleLabel.Font = new Font("Segoe UI", 19f, FontStyle.Bold);
            titleLabel.Location = new Point(84, 14);
            titleLabel.Size = new Size(320, 38);

            var subtitleLabel = new Label();
            subtitleLabel.Text = "Instalador v" + AppVersion;
            subtitleLabel.ForeColor = Color.DimGray;
            subtitleLabel.Location = new Point(86, 52);
            subtitleLabel.Size = new Size(180, 20);

            var infoLabel = new Label();
            infoLabel.Text =
                "Este instalador va a:" + Environment.NewLine +
                "- Copiar MailCopier a tu carpeta de usuario" + Environment.NewLine +
                "- Registrar la app para enlaces mailto:" + Environment.NewLine +
                "- Crear accesos directos y el desinstalador" + Environment.NewLine +
                "- Dejar listo el auto inicio sin systray";
            infoLabel.Location = new Point(22, 92);
            infoLabel.Size = new Size(530, 86);

            var pathTitleLabel = new Label();
            pathTitleLabel.Text = "Directorio de instalacion:";
            pathTitleLabel.Location = new Point(22, 180);
            pathTitleLabel.Size = new Size(170, 20);

            pathValueLabel = new Label();
            pathValueLabel.Text = installDirectory;
            pathValueLabel.Font = new Font("Consolas", 8.7f);
            pathValueLabel.Location = new Point(22, 202);
            pathValueLabel.Size = new Size(556, 34);

            progressBar = new ProgressBar();
            progressBar.Location = new Point(22, 242);
            progressBar.Size = new Size(556, 20);
            progressBar.Minimum = 0;
            progressBar.Maximum = 100;

            statusLabel = new Label();
            statusLabel.Text = "Listo para instalar.";
            statusLabel.Location = new Point(22, 268);
            statusLabel.Size = new Size(556, 20);

            suggestionPanel = new Panel();
            suggestionPanel.Location = new Point(22, 294);
            suggestionPanel.Size = new Size(556, 44);
            suggestionPanel.BackColor = Color.FromArgb(245, 246, 247);

            recommendationLabel = new Label();
            recommendationLabel.Text = "Las sugerencias y el resultado se mostraran aqui.";
            recommendationLabel.ForeColor = Color.FromArgb(70, 70, 70);
            recommendationLabel.Font = new Font("Segoe UI Semibold", 9f);
            recommendationLabel.Location = new Point(12, 12);
            recommendationLabel.Size = new Size(532, 20);
            suggestionPanel.Controls.Add(recommendationLabel);

            logBox = new RichTextBox();
            logBox.Location = new Point(22, 348);
            logBox.Size = new Size(556, 96);
            logBox.ReadOnly = true;
            logBox.ScrollBars = RichTextBoxScrollBars.Vertical;
            logBox.BackColor = Color.White;
            logBox.BorderStyle = BorderStyle.FixedSingle;
            logBox.DetectUrls = false;

            installButton = new Button();
            installButton.Location = new Point(292, 12);
            installButton.Size = new Size(138, 36);
            installButton.Click += delegate { StartInstall(); };

            closeButton = new Button();
            closeButton.Text = "Cerrar setup";
            closeButton.Location = new Point(440, 12);
            closeButton.Size = new Size(138, 36);
            closeButton.Click += delegate { Close(); };

            footerPanel = new Panel();
            footerPanel.Location = new Point(0, 460);
            footerPanel.Size = new Size(600, 60);
            footerPanel.BackColor = Color.FromArgb(244, 244, 244);

            var footerDivider = new Panel();
            footerDivider.Dock = DockStyle.Top;
            footerDivider.Height = 1;
            footerDivider.BackColor = Color.FromArgb(220, 220, 220);

            footerPanel.Controls.Add(footerDivider);
            footerPanel.Controls.Add(installButton);
            footerPanel.Controls.Add(closeButton);

            Controls.Add(logo);
            Controls.Add(titleLabel);
            Controls.Add(subtitleLabel);
            Controls.Add(infoLabel);
            Controls.Add(pathTitleLabel);
            Controls.Add(pathValueLabel);
            Controls.Add(progressBar);
            Controls.Add(statusLabel);
            Controls.Add(suggestionPanel);
            Controls.Add(logBox);
            Controls.Add(footerPanel);

            RefreshInstallMode();
        }

        void StartInstall()
        {
            if (isInstalling)
                return;

            isInstalling = true;
            installButton.Enabled = false;
            closeButton.Enabled = false;
            SetRecommendation(
                isReinstallMode
                    ? "Reinstalando. El setup intentara detener MailCopier antes de copiar los archivos."
                    : "Instalando. Espera a que termine el proceso.",
                Color.FromArgb(70, 70, 70),
                Color.FromArgb(245, 246, 247));
            logBox.Clear();
            AppendLog(
                "Inicio de " + (isReinstallMode ? "reinstalacion" : "instalacion") + " de MailCopier " + AppVersion + ".");

            var thread = new Thread(DoInstall);
            thread.IsBackground = true;
            thread.Start();
        }

        void DoInstall()
        {
            string installDir = installDirectory;
            string exePath = Path.Combine(installDir, "MailCopier.exe");
            string uninstallPath = Path.Combine(installDir, "Uninstaller.exe");
            string icoPath = Path.Combine(installDir, "icon.ico");
            string pngPath = Path.Combine(installDir, "icon.png");

            try
            {
                if (isReinstallMode)
                    AppendLog("Se detecto una instalacion existente. El setup intentara detener MailCopier para reinstalar.");

                SetStatus(isReinstallMode ? "Preparando reinstalacion..." : "Cerrando version anterior...", 8);
                AppendLog("Cerrando cualquier instancia previa de MailCopier.");
                StopRunningMailCopier();
                WaitForFileRelease(exePath, 10000);
                WaitForFileRelease(uninstallPath, 6000);

                SetStatus("Creando directorio de instalacion...", 18);
                AppendLog("Directorio de instalacion: " + installDir);
                Directory.CreateDirectory(installDir);

                SetStatus("Extrayendo archivos...", 35);
                AppendLog("Copiando MailCopier.exe, Uninstaller.exe y los iconos.");
                WriteResourceToFile("MailCopier.exe", exePath);
                WriteResourceToFile("Uninstaller.exe", uninstallPath);
                WriteResourceToFile("icon.ico", icoPath);
                WriteResourceToFile("icon.png", pngPath);

                SetStatus("Registrando la aplicacion...", 58);
                AppendLog("Registrando App Paths, Programas predeterminados y desinstalacion.");
                RegisterAppPaths(exePath, installDir);
                RegisterMailtoCandidate(exePath, icoPath);
                RegisterUninstaller(uninstallPath, exePath, installDir);

                SetStatus("Creando accesos directos...", 74);
                AppendLog("Creando accesos directos en el menu Inicio.");
                CreateShortcuts(exePath, uninstallPath);

                SetStatus("Notificando cambios a Windows...", 88);
                AppendLog("Actualizando asociaciones y cache del shell.");
                NotifyShell();

                SetStatus("Iniciando MailCopier...", 95);
                AppendLog("Lanzando la aplicacion instalada.");
                StartInstalledApp(exePath, installDir);

                SetStatus("Instalacion completada.", 100);
                AppendLog("MailCopier se instalo correctamente.");
                AppendLog(
                    "Sugerencia: si Windows pregunta como abrir enlaces mailto:, elige MailCopier.",
                    Color.FromArgb(0, 116, 85));
                AppendLog("Ya puedes cerrar este setup.", Color.FromArgb(0, 116, 85));
                FinishInstall(
                    true,
                    isReinstallMode
                        ? "Reinstalacion completada. Revisa las notas de abajo y luego cierra el setup."
                        : "Instalacion completada. Revisa las notas de abajo y luego cierra el setup.");
            }
            catch (Exception ex)
            {
                AppendLog("Error durante la instalacion: " + ex.Message, Color.FromArgb(170, 40, 40));
                FinishInstall(
                    false,
                    isReinstallMode
                        ? "La reinstalacion no termino bien. Revisa el detalle de abajo."
                        : "La instalacion no termino bien. Revisa el detalle de abajo.");
            }
        }

        void FinishInstall(bool success, string message)
        {
            if (InvokeRequired)
            {
                BeginInvoke((Action)delegate { FinishInstall(success, message); });
                return;
            }

            isInstalling = false;
            closeButton.Enabled = true;
            installButton.Enabled = !success;
            RefreshInstallMode();
            SetRecommendation(
                message,
                success ? Color.FromArgb(0, 116, 85) : Color.FromArgb(170, 40, 40),
                success ? Color.FromArgb(236, 248, 243) : Color.FromArgb(252, 239, 239));
            closeButton.Text = "Cerrar setup";
        }

        void SetStatus(string text, int value)
        {
            if (InvokeRequired)
            {
                BeginInvoke((Action)delegate { SetStatus(text, value); });
                return;
            }

            statusLabel.Text = text;
            progressBar.Value = Math.Max(progressBar.Minimum, Math.Min(progressBar.Maximum, value));
        }

        void AppendLog(string text)
        {
            AppendLog(text, Color.Black);
        }

        void AppendLog(string text, Color color)
        {
            if (InvokeRequired)
            {
                BeginInvoke((Action)delegate { AppendLog(text, color); });
                return;
            }

            if (logBox.TextLength > 0)
                logBox.AppendText(Environment.NewLine);

            logBox.SelectionStart = logBox.TextLength;
            logBox.SelectionLength = 0;
            logBox.SelectionColor = color;
            logBox.AppendText(text);
            logBox.SelectionColor = logBox.ForeColor;
            logBox.SelectionStart = logBox.TextLength;
            logBox.ScrollToCaret();
        }

        void SetRecommendation(string text, Color foreColor, Color backColor)
        {
            if (InvokeRequired)
            {
                BeginInvoke((Action)delegate { SetRecommendation(text, foreColor, backColor); });
                return;
            }

            recommendationLabel.Text = text;
            recommendationLabel.ForeColor = foreColor;
            suggestionPanel.BackColor = backColor;
        }

        void RefreshInstallMode()
        {
            isReinstallMode = DetectExistingInstall();
            installButton.Text = isReinstallMode ? "Reinstalar" : "Instalar";

            if (isInstalling)
                return;

            if (isReinstallMode)
            {
                statusLabel.Text = "Listo para reinstalar.";
                SetRecommendation(
                    "Se detecto una instalacion previa. Puedes reinstalar y el setup cerrara MailCopier por ti.",
                    Color.FromArgb(0, 116, 85),
                    Color.FromArgb(236, 248, 243));
            }
            else
            {
                statusLabel.Text = "Listo para instalar.";
                SetRecommendation(
                    "Las sugerencias y el resultado se mostraran aqui.",
                    Color.FromArgb(70, 70, 70),
                    Color.FromArgb(245, 246, 247));
            }
        }

        bool DetectExistingInstall()
        {
            return
                File.Exists(Path.Combine(installDirectory, "MailCopier.exe")) ||
                File.Exists(Path.Combine(installDirectory, "Uninstaller.exe"));
        }

        static string GetInstallDirectory()
        {
            return Path.Combine(
                Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
                AppName);
        }

        static void StopRunningMailCopier()
        {
            for (int pass = 0; pass < 4; pass++)
            {
                bool foundRunning = false;
                Process[] processes = Process.GetProcessesByName("MailCopier");
                foreach (Process process in processes)
                {
                    try
                    {
                        if (process.HasExited)
                            continue;

                        foundRunning = true;
                        process.Kill();
                        if (!process.WaitForExit(5000))
                            throw new IOException("MailCopier sigue en ejecucion.");
                    }
                    catch { }
                    finally
                    {
                        process.Dispose();
                    }
                }

                if (!foundRunning)
                    return;

                Thread.Sleep(400);
            }
        }

        static void WriteResourceToFile(string resourceName, string path)
        {
            byte[] bytes = ReadResourceBytes(resourceName);
            Exception lastError = null;

            for (int attempt = 0; attempt < 8; attempt++)
            {
                try
                {
                    WaitForFileRelease(path, 1500);

                    using (var file = new FileStream(path, FileMode.Create, FileAccess.Write, FileShare.None))
                        file.Write(bytes, 0, bytes.Length);

                    return;
                }
                catch (IOException ex)
                {
                    lastError = ex;
                }
                catch (UnauthorizedAccessException ex)
                {
                    lastError = ex;
                }

                StopRunningMailCopier();
                Thread.Sleep(500);
            }

            if (lastError != null)
                throw lastError;
        }

        static byte[] ReadResourceBytes(string resourceName)
        {
            using (Stream resource = Assembly.GetExecutingAssembly().GetManifestResourceStream(resourceName))
            {
                if (resource == null)
                    throw new FileNotFoundException("No se encontro el recurso embebido " + resourceName + ".");

                using (var memory = new MemoryStream())
                {
                    resource.CopyTo(memory);
                    return memory.ToArray();
                }
            }
        }

        static void WaitForFileRelease(string path, int timeoutMs)
        {
            if (!File.Exists(path))
                return;

            DateTime deadline = DateTime.UtcNow.AddMilliseconds(timeoutMs);
            while (DateTime.UtcNow <= deadline)
            {
                try
                {
                    using (var stream = new FileStream(path, FileMode.Open, FileAccess.ReadWrite, FileShare.None))
                        return;
                }
                catch (IOException)
                {
                    Thread.Sleep(250);
                }
                catch (UnauthorizedAccessException)
                {
                    Thread.Sleep(250);
                }
            }

            throw new IOException("El archivo sigue en uso: " + path);
        }

        static void RegisterAppPaths(string exePath, string installDir)
        {
            using (RegistryKey key = Registry.CurrentUser.CreateSubKey(
                @"Software\Microsoft\Windows\CurrentVersion\App Paths\MailCopier.exe"))
            {
                if (key == null) return;

                key.SetValue("", exePath, RegistryValueKind.String);
                key.SetValue("Path", installDir, RegistryValueKind.String);
            }
        }

        static void RegisterMailtoCandidate(string exePath, string iconPath)
        {
            string command = Quote(exePath) + " \"%1\"";
            string iconValue = exePath + ",0";

            using (RegistryKey progId = Registry.CurrentUser.CreateSubKey(@"Software\Classes\" + MailtoProgId))
            {
                if (progId != null)
                {
                    progId.SetValue("", "URL:MailCopier Mail Handler", RegistryValueKind.String);
                    progId.SetValue("URL Protocol", "", RegistryValueKind.String);
                    progId.SetValue("FriendlyTypeName", "MailCopier", RegistryValueKind.String);

                    using (RegistryKey defaultIcon = progId.CreateSubKey("DefaultIcon"))
                    {
                        if (defaultIcon != null)
                            defaultIcon.SetValue("", iconValue, RegistryValueKind.String);
                    }

                    using (RegistryKey openCommand = progId.CreateSubKey(@"shell\open\command"))
                    {
                        if (openCommand != null)
                            openCommand.SetValue("", command, RegistryValueKind.String);
                    }
                }
            }

            using (RegistryKey appRoot = Registry.CurrentUser.CreateSubKey(@"Software\Classes\Applications\MailCopier.exe"))
            {
                if (appRoot != null)
                {
                    appRoot.SetValue("FriendlyAppName", AppName, RegistryValueKind.String);

                    using (RegistryKey defaultIcon = appRoot.CreateSubKey("DefaultIcon"))
                    {
                        if (defaultIcon != null)
                            defaultIcon.SetValue("", iconValue, RegistryValueKind.String);
                    }

                    using (RegistryKey commandKey = appRoot.CreateSubKey(@"shell\open\command"))
                    {
                        if (commandKey != null)
                            commandKey.SetValue("", command, RegistryValueKind.String);
                    }
                }
            }

            using (RegistryKey openWithProgIds = Registry.CurrentUser.CreateSubKey(@"Software\Classes\mailto\OpenWithProgids"))
            {
                if (openWithProgIds != null)
                    openWithProgIds.SetValue(MailtoProgId, "", RegistryValueKind.String);
            }

            using (RegistryKey capabilities = Registry.CurrentUser.CreateSubKey(@"Software\MailCopier\Capabilities"))
            {
                if (capabilities != null)
                {
                    capabilities.SetValue("ApplicationName", AppName, RegistryValueKind.String);
                    capabilities.SetValue(
                        "ApplicationDescription",
                        "Copia el email al portapapeles al hacer clic en un enlace mailto:",
                        RegistryValueKind.String);
                    capabilities.SetValue("ApplicationIcon", iconValue, RegistryValueKind.String);

                    using (RegistryKey urlAssociations = capabilities.CreateSubKey("UrlAssociations"))
                    {
                        if (urlAssociations != null)
                            urlAssociations.SetValue("mailto", MailtoProgId, RegistryValueKind.String);
                    }
                }
            }

            using (RegistryKey registeredApps = Registry.CurrentUser.CreateSubKey(@"Software\RegisteredApplications"))
            {
                if (registeredApps != null)
                    registeredApps.SetValue("MailCopier", @"Software\MailCopier\Capabilities", RegistryValueKind.String);
            }
        }

        static void RegisterUninstaller(string uninstallPath, string exePath, string installDir)
        {
            using (RegistryKey key = Registry.CurrentUser.CreateSubKey(
                @"Software\Microsoft\Windows\CurrentVersion\Uninstall\MailCopier"))
            {
                if (key == null) return;

                key.SetValue("DisplayName", AppName, RegistryValueKind.String);
                key.SetValue("DisplayVersion", AppVersion, RegistryValueKind.String);
                key.SetValue("Publisher", Publisher, RegistryValueKind.String);
                key.SetValue("DisplayIcon", exePath + ",0", RegistryValueKind.String);
                key.SetValue("InstallLocation", installDir, RegistryValueKind.String);
                key.SetValue("InstallDate", DateTime.Now.ToString("yyyyMMdd"), RegistryValueKind.String);
                key.SetValue("UninstallString", Quote(uninstallPath), RegistryValueKind.String);
                key.SetValue("QuietUninstallString", Quote(uninstallPath), RegistryValueKind.String);
                key.SetValue("URLInfoAbout", Website, RegistryValueKind.String);
                key.SetValue("NoModify", 1, RegistryValueKind.DWord);
                key.SetValue("NoRepair", 1, RegistryValueKind.DWord);
                key.SetValue("EstimatedSize", EstimateDirectorySizeKb(installDir), RegistryValueKind.DWord);
            }
        }

        static int EstimateDirectorySizeKb(string path)
        {
            try
            {
                long size = 0;
                DirectoryInfo directory = new DirectoryInfo(path);
                FileInfo[] files = directory.GetFiles("*", SearchOption.AllDirectories);
                foreach (FileInfo file in files)
                    size += file.Length;

                return (int)Math.Max(1, size / 1024);
            }
            catch
            {
                return 1;
            }
        }

        static void CreateShortcuts(string exePath, string uninstallPath)
        {
            string programsPath = Environment.GetFolderPath(Environment.SpecialFolder.Programs);
            Directory.CreateDirectory(programsPath);

            CreateShortcut(
                Path.Combine(programsPath, "MailCopier.lnk"),
                exePath,
                "",
                "Abrir MailCopier");

            CreateShortcut(
                Path.Combine(programsPath, "Desinstalar MailCopier.lnk"),
                uninstallPath,
                "",
                "Desinstalar MailCopier");
        }

        static void CreateShortcut(string shortcutPath, string targetPath, string arguments, string description)
        {
            Type shellType = Type.GetTypeFromProgID("WScript.Shell");
            if (shellType == null)
                return;

            object shell = null;
            object shortcut = null;

            try
            {
                shell = Activator.CreateInstance(shellType);
                shortcut = shellType.InvokeMember(
                    "CreateShortcut",
                    BindingFlags.InvokeMethod,
                    null,
                    shell,
                    new object[] { shortcutPath });

                Type shortcutType = shortcut.GetType();
                shortcutType.InvokeMember("TargetPath", BindingFlags.SetProperty, null, shortcut, new object[] { targetPath });
                shortcutType.InvokeMember("Arguments", BindingFlags.SetProperty, null, shortcut, new object[] { arguments });
                shortcutType.InvokeMember(
                    "WorkingDirectory",
                    BindingFlags.SetProperty,
                    null,
                    shortcut,
                    new object[] { Path.GetDirectoryName(targetPath) ?? "" });
                shortcutType.InvokeMember("Description", BindingFlags.SetProperty, null, shortcut, new object[] { description });
                shortcutType.InvokeMember("IconLocation", BindingFlags.SetProperty, null, shortcut, new object[] { targetPath + ",0" });
                shortcutType.InvokeMember("Save", BindingFlags.InvokeMethod, null, shortcut, null);
            }
            catch { }
            finally
            {
                if (shortcut != null && Marshal.IsComObject(shortcut))
                    Marshal.ReleaseComObject(shortcut);

                if (shell != null && Marshal.IsComObject(shell))
                    Marshal.ReleaseComObject(shell);
            }
        }

        static void NotifyShell()
        {
            SHChangeNotify(ShcneAssocChanged, ShcnfFlush, IntPtr.Zero, IntPtr.Zero);
            Thread.Sleep(1000);
        }

        static void StartInstalledApp(string exePath, string installDir)
        {
            var startInfo = new ProcessStartInfo();
            startInfo.FileName = exePath;
            startInfo.WorkingDirectory = installDir;
            startInfo.UseShellExecute = true;
            Process.Start(startInfo);
        }

        static string Quote(string value)
        {
            return "\"" + value + "\"";
        }

        static Icon LoadIconResource(string name)
        {
            try
            {
                using (Stream stream = Assembly.GetExecutingAssembly().GetManifestResourceStream(name))
                {
                    if (stream == null)
                        return null;

                    return new Icon(stream);
                }
            }
            catch
            {
                return null;
            }
        }

        static Image LoadImageResource(string name)
        {
            try
            {
                using (Stream stream = Assembly.GetExecutingAssembly().GetManifestResourceStream(name))
                {
                    if (stream == null)
                        return null;

                    return Image.FromStream(stream);
                }
            }
            catch
            {
                return null;
            }
        }

        protected override void OnFormClosing(FormClosingEventArgs e)
        {
            if (isInstalling)
            {
                e.Cancel = true;
                SetRecommendation(
                    "La instalacion sigue en curso. Espera a que termine y luego cierra el setup.",
                    Color.FromArgb(170, 110, 0),
                    Color.FromArgb(255, 246, 219));
            }

            base.OnFormClosing(e);
        }
    }
}
