using System;
using System.Diagnostics;
using System.Drawing;
using System.IO;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
using System.Windows.Forms;
using Microsoft.Win32;

[assembly: AssemblyTitle("Uninstaller")]
[assembly: AssemblyDescription("Desinstalador de MailCopier")]
[assembly: AssemblyCompany("@artistaproducer")]
[assembly: AssemblyProduct("MailCopier Uninstaller")]
[assembly: AssemblyCopyright("2026")]
[assembly: AssemblyVersion("1.2.2.0")]
[assembly: AssemblyFileVersion("1.2.2.0")]

namespace MailCopierUninstaller
{
    static class Program
    {
        [STAThread]
        static void Main()
        {
            Application.EnableVisualStyles();
            Application.SetCompatibleTextRenderingDefault(false);
            Application.Run(new UninstallForm());
        }
    }

    sealed class UninstallForm : Form
    {
        const int ShcneAssocChanged = 0x08000000;
        const uint ShcnfFlush = 0x1000;

        Label statusLabel;
        Label noteLabel;
        ProgressBar progressBar;
        Button uninstallButton;
        Button closeButton;
        Panel footerPanel;
        bool isUninstalling;
        bool uninstallCompleted;
        bool cleanupScheduled;
        string cleanupInstallDir;

        [DllImport("shell32.dll")]
        static extern void SHChangeNotify(int wEventId, uint uFlags, IntPtr dwItem1, IntPtr dwItem2);

        public UninstallForm()
        {
            Text = "MailCopier - Desinstalar";
            StartPosition = FormStartPosition.CenterScreen;
            FormBorderStyle = FormBorderStyle.FixedDialog;
            MaximizeBox = false;
            MinimizeBox = false;
            AutoScaleMode = AutoScaleMode.Dpi;
            ClientSize = new Size(520, 290);
            Font = new Font("Segoe UI", 9f);

            string iconPath = Path.Combine(Path.GetDirectoryName(Assembly.GetExecutingAssembly().Location), "icon.ico");
            if (File.Exists(iconPath))
            {
                try { Icon = new Icon(iconPath); } catch { }
            }

            InitializeUi();
        }

        void InitializeUi()
        {
            var titleLabel = new Label();
            titleLabel.Text = "Desinstalar MailCopier";
            titleLabel.Font = new Font("Segoe UI", 16f, FontStyle.Bold);
            titleLabel.Location = new Point(20, 18);
            titleLabel.Size = new Size(320, 34);

            var bodyLabel = new Label();
            bodyLabel.Text =
                "Esto va a eliminar MailCopier, sus accesos directos y los registros" +
                Environment.NewLine +
                "de integracion que se crearon en tu perfil de Windows.";
            bodyLabel.Location = new Point(22, 64);
            bodyLabel.Size = new Size(470, 46);

            noteLabel = new Label();
            noteLabel.Text = "El resultado se mostrara aqui y podras cerrar esta ventana al final.";
            noteLabel.ForeColor = Color.FromArgb(70, 70, 70);
            noteLabel.Location = new Point(22, 118);
            noteLabel.Size = new Size(470, 20);

            progressBar = new ProgressBar();
            progressBar.Location = new Point(22, 150);
            progressBar.Size = new Size(470, 20);
            progressBar.Minimum = 0;
            progressBar.Maximum = 100;

            statusLabel = new Label();
            statusLabel.Text = "Listo para desinstalar.";
            statusLabel.Location = new Point(22, 176);
            statusLabel.Size = new Size(470, 20);

            uninstallButton = new Button();
            uninstallButton.Text = "Desinstalar";
            uninstallButton.Location = new Point(214, 12);
            uninstallButton.Size = new Size(136, 36);
            uninstallButton.Click += delegate { StartUninstall(); };

            closeButton = new Button();
            closeButton.Text = "Cerrar";
            closeButton.Location = new Point(362, 12);
            closeButton.Size = new Size(136, 36);
            closeButton.Click += delegate { Close(); };

            footerPanel = new Panel();
            footerPanel.Location = new Point(0, 230);
            footerPanel.Size = new Size(520, 60);
            footerPanel.BackColor = Color.FromArgb(244, 244, 244);

            var footerDivider = new Panel();
            footerDivider.Dock = DockStyle.Top;
            footerDivider.Height = 1;
            footerDivider.BackColor = Color.FromArgb(220, 220, 220);

            footerPanel.Controls.Add(footerDivider);
            footerPanel.Controls.Add(uninstallButton);
            footerPanel.Controls.Add(closeButton);

            Controls.Add(titleLabel);
            Controls.Add(bodyLabel);
            Controls.Add(noteLabel);
            Controls.Add(progressBar);
            Controls.Add(statusLabel);
            Controls.Add(footerPanel);
        }

        void StartUninstall()
        {
            if (isUninstalling)
                return;

            isUninstalling = true;
            uninstallButton.Enabled = false;
            closeButton.Enabled = false;
            SetNote("Desinstalando. Espera a que termine el proceso.", Color.FromArgb(70, 70, 70));

            var thread = new Thread(DoUninstall);
            thread.IsBackground = true;
            thread.Start();
        }

        void DoUninstall()
        {
            string uninstallerPath = Assembly.GetExecutingAssembly().Location;
            string installDir = Path.GetDirectoryName(uninstallerPath);

            try
            {
                SetStatus("Cerrando MailCopier...", 15);
                StopRunningMailCopier();

                SetStatus("Eliminando accesos directos...", 35);
                DeleteShortcuts();

                SetStatus("Eliminando registros...", 60);
                DeleteRegistryEntries();

                SetStatus("Notificando cambios a Windows...", 80);
                NotifyShell();

                SetStatus("Listo para cerrar.", 95);

                SetStatus("Desinstalacion completada.", 100);
                FinishUninstall(true, "Desinstalacion completada. Ya puedes cerrar esta ventana.", installDir);
            }
            catch (Exception ex)
            {
                FinishUninstall(false, "Error durante la desinstalacion: " + ex.Message, null);
            }
        }

        void FinishUninstall(bool success, string message, string installDir)
        {
            if (InvokeRequired)
            {
                BeginInvoke((Action)delegate { FinishUninstall(success, message, installDir); });
                return;
            }

            isUninstalling = false;
            uninstallCompleted = success;
            uninstallButton.Enabled = !success;
            closeButton.Enabled = true;
            cleanupInstallDir = installDir;
            SetNote(
                message,
                success ? Color.FromArgb(0, 116, 85) : Color.FromArgb(170, 40, 40));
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

        void SetNote(string text, Color color)
        {
            if (InvokeRequired)
            {
                BeginInvoke((Action)delegate { SetNote(text, color); });
                return;
            }

            noteLabel.Text = text;
            noteLabel.ForeColor = color;
        }

        static void StopRunningMailCopier()
        {
            Process[] processes = Process.GetProcessesByName("MailCopier");
            foreach (Process process in processes)
            {
                try
                {
                    if (process.HasExited)
                        continue;

                    process.Kill();
                    process.WaitForExit(4000);
                }
                catch { }
                finally
                {
                    process.Dispose();
                }
            }
        }

        static void DeleteShortcuts()
        {
            string programsPath = Environment.GetFolderPath(Environment.SpecialFolder.Programs);
            DeleteIfExists(Path.Combine(programsPath, "MailCopier.lnk"));
            DeleteIfExists(Path.Combine(programsPath, "Desinstalar MailCopier.lnk"));
        }

        static void DeleteRegistryEntries()
        {
            DeleteSubKeyTree(Registry.CurrentUser, @"Software\MailCopier");
            DeleteSubKeyTree(Registry.CurrentUser, @"Software\Classes\MailCopier.mailto");
            DeleteSubKeyTree(Registry.CurrentUser, @"Software\Classes\mailcopier");
            DeleteSubKeyTree(Registry.CurrentUser, @"Software\Classes\Applications\MailCopier.exe");
            DeleteSubKeyTree(Registry.CurrentUser, @"Software\Microsoft\Windows\CurrentVersion\App Paths\MailCopier.exe");
            DeleteSubKeyTree(Registry.CurrentUser, @"Software\Microsoft\Windows\CurrentVersion\Uninstall\MailCopier");

            using (RegistryKey registeredApps = Registry.CurrentUser.OpenSubKey(@"Software\RegisteredApplications", true))
            {
                if (registeredApps != null)
                    registeredApps.DeleteValue("MailCopier", false);
            }

            using (RegistryKey openWithProgIds = Registry.CurrentUser.OpenSubKey(@"Software\Classes\mailto\OpenWithProgids", true))
            {
                if (openWithProgIds != null)
                    openWithProgIds.DeleteValue("MailCopier.mailto", false);
            }

            using (RegistryKey runKey = Registry.CurrentUser.OpenSubKey(
                @"Software\Microsoft\Windows\CurrentVersion\Run",
                true))
            {
                if (runKey != null)
                    runKey.DeleteValue("MailCopier", false);
            }
        }

        static void DeleteSubKeyTree(RegistryKey root, string path)
        {
            try { root.DeleteSubKeyTree(path); } catch { }
        }

        static void NotifyShell()
        {
            SHChangeNotify(ShcneAssocChanged, ShcnfFlush, IntPtr.Zero, IntPtr.Zero);
            Thread.Sleep(1000);
        }

        static void ScheduleFolderCleanup(string installDir)
        {
            string scriptPath = Path.Combine(Path.GetTempPath(), "mailcopier_uninstall_cleanup.bat");
            string script =
                "@echo off" + Environment.NewLine +
                ":retry" + Environment.NewLine +
                "rmdir /s /q " + Quote(installDir) + Environment.NewLine +
                "if exist " + Quote(installDir) + " (" + Environment.NewLine +
                "  timeout /t 2 /nobreak > nul" + Environment.NewLine +
                "  goto retry" + Environment.NewLine +
                ")" + Environment.NewLine +
                "del /f /q " + Quote(scriptPath) + Environment.NewLine;

            File.WriteAllText(scriptPath, script, Encoding.ASCII);

            var startInfo = new ProcessStartInfo();
            startInfo.FileName = "cmd.exe";
            startInfo.Arguments = "/c " + Quote(scriptPath);
            startInfo.CreateNoWindow = true;
            startInfo.UseShellExecute = false;
            startInfo.WindowStyle = ProcessWindowStyle.Hidden;
            Process.Start(startInfo);
        }

        static void DeleteIfExists(string path)
        {
            try
            {
                if (File.Exists(path))
                    File.Delete(path);
            }
            catch { }
        }

        static string Quote(string value)
        {
            return "\"" + value + "\"";
        }

        protected override void OnFormClosing(FormClosingEventArgs e)
        {
            if (isUninstalling)
            {
                e.Cancel = true;
                SetNote(
                    "La desinstalacion sigue en curso. Espera a que termine y luego cierra esta ventana.",
                    Color.FromArgb(170, 110, 0));
            }
            else if (uninstallCompleted && !cleanupScheduled && !string.IsNullOrEmpty(cleanupInstallDir))
            {
                cleanupScheduled = true;
                ScheduleFolderCleanup(cleanupInstallDir);
            }

            base.OnFormClosing(e);
        }
    }
}
