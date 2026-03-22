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
[assembly: AssemblyVersion("1.2.1.0")]
[assembly: AssemblyFileVersion("1.2.1.0")]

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
        ProgressBar progressBar;
        Button uninstallButton;
        Button cancelButton;

        [DllImport("shell32.dll")]
        static extern void SHChangeNotify(int wEventId, uint uFlags, IntPtr dwItem1, IntPtr dwItem2);

        public UninstallForm()
        {
            Text = "MailCopier - Desinstalar";
            StartPosition = FormStartPosition.CenterScreen;
            FormBorderStyle = FormBorderStyle.FixedDialog;
            MaximizeBox = false;
            MinimizeBox = false;
            ClientSize = new Size(500, 230);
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
            bodyLabel.Size = new Size(440, 46);

            progressBar = new ProgressBar();
            progressBar.Location = new Point(22, 132);
            progressBar.Size = new Size(330, 20);
            progressBar.Minimum = 0;
            progressBar.Maximum = 100;

            statusLabel = new Label();
            statusLabel.Text = "Listo para desinstalar.";
            statusLabel.Location = new Point(22, 158);
            statusLabel.Size = new Size(330, 20);

            uninstallButton = new Button();
            uninstallButton.Text = "Desinstalar";
            uninstallButton.Location = new Point(368, 129);
            uninstallButton.Size = new Size(110, 30);
            uninstallButton.Click += delegate { StartUninstall(); };

            cancelButton = new Button();
            cancelButton.Text = "Cancelar";
            cancelButton.Location = new Point(368, 91);
            cancelButton.Size = new Size(110, 30);
            cancelButton.Click += delegate { Close(); };

            Controls.Add(titleLabel);
            Controls.Add(bodyLabel);
            Controls.Add(progressBar);
            Controls.Add(statusLabel);
            Controls.Add(uninstallButton);
            Controls.Add(cancelButton);
        }

        void StartUninstall()
        {
            uninstallButton.Enabled = false;
            cancelButton.Enabled = false;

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

                SetStatus("Programando limpieza final...", 95);
                ScheduleFolderCleanup(installDir, uninstallerPath);

                SetStatus("Desinstalacion completada.", 100);
                BeginInvoke((Action)delegate
                {
                    MessageBox.Show(
                        "MailCopier fue desinstalado correctamente.",
                        "Desinstalacion completada",
                        MessageBoxButtons.OK,
                        MessageBoxIcon.Information);
                    Close();
                });
            }
            catch (Exception ex)
            {
                BeginInvoke((Action)delegate
                {
                    uninstallButton.Enabled = true;
                    cancelButton.Enabled = true;
                    MessageBox.Show(
                        "Error durante la desinstalacion:\n" + ex.Message,
                        "Error",
                        MessageBoxButtons.OK,
                        MessageBoxIcon.Error);
                });
            }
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

        static void ScheduleFolderCleanup(string installDir, string uninstallerPath)
        {
            string scriptPath = Path.Combine(Path.GetTempPath(), "mailcopier_uninstall_cleanup.bat");
            string script =
                "@echo off" + Environment.NewLine +
                "ping 127.0.0.1 -n 3 > nul" + Environment.NewLine +
                "rmdir /s /q " + Quote(installDir) + Environment.NewLine +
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
    }
}
