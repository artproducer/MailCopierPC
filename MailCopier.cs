using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.IO;
using System.IO.Pipes;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Threading;
using System.Windows.Forms;
using Microsoft.Win32;

[assembly: AssemblyTitle("MailCopier")]
[assembly: AssemblyDescription("Copia emails al portapapeles al hacer clic en cualquier enlace mailto:")]
[assembly: AssemblyCompany("@artistaproducer")]
[assembly: AssemblyProduct("MailCopier")]
[assembly: AssemblyCopyright("2026")]
[assembly: AssemblyVersion("1.2.3.0")]
[assembly: AssemblyFileVersion("1.2.3.0")]

namespace MailCopier
{
    sealed class AppLaunch
    {
        public string Email;
    }

    static class Program
    {
        const string MutexName = "MailCopier_SingleInstance_Mutex";
        const string PipeName = "MailCopier_IPC_Pipe";

        [STAThread]
        static void Main(string[] args)
        {
            Application.EnableVisualStyles();
            Application.SetCompatibleTextRenderingDefault(false);

            AppLaunch launch = ParseLaunch(args);

            bool createdNew;
            var mutex = new Mutex(true, MutexName, out createdNew);

            if (!createdNew)
            {
                if (!string.IsNullOrEmpty(launch.Email))
                    SendToPrimary(launch.Email);

                mutex.Close();
                return;
            }

            BackgroundRuntime runtime = null;

            try
            {
                AutoStartRegistration.EnsureInstalled();

                runtime = new BackgroundRuntime(PipeName);

                if (!string.IsNullOrEmpty(launch.Email))
                    runtime.QueueEmail(launch.Email);

                Application.Run();
            }
            finally
            {
                if (runtime != null)
                    runtime.Dispose();

                mutex.ReleaseMutex();
                mutex.Close();
            }
        }

        static AppLaunch ParseLaunch(string[] args)
        {
            var launch = new AppLaunch { Email = "" };

            if (args == null || args.Length == 0)
                return launch;

            launch.Email = ParseEmail(args[0] ?? "");
            return launch;
        }

        static string ParseEmail(string arg)
        {
            if (string.IsNullOrWhiteSpace(arg))
                return "";

            if (arg.StartsWith("mailto:", StringComparison.OrdinalIgnoreCase))
                arg = arg.Substring(7);

            int q = arg.IndexOf('?');
            if (q >= 0)
                arg = arg.Substring(0, q);

            return Uri.UnescapeDataString(arg).Trim();
        }

        static void SendToPrimary(string email)
        {
            try
            {
                using (var client = new NamedPipeClientStream(".", PipeName, PipeDirection.Out))
                {
                    client.Connect(1500);

                    using (var sw = new StreamWriter(client))
                    {
                        sw.AutoFlush = true;
                        sw.WriteLine(email);
                    }
                }
            }
            catch { }
        }
    }

    sealed class BackgroundRuntime : IDisposable
    {
        readonly string pipeName;
        readonly Control invoker;
        Thread pipeThread;
        bool running = true;
        ToastForm currentToast;

        public BackgroundRuntime(string pipe)
        {
            pipeName = pipe;
            invoker = new Control();

            IntPtr handle = invoker.Handle;
            StartPipeServer();
        }

        public void QueueEmail(string email)
        {
            if (string.IsNullOrEmpty(email))
                return;

            var timer = new System.Windows.Forms.Timer { Interval = 200 };
            timer.Tick += delegate
            {
                timer.Stop();
                timer.Dispose();
                HandleEmail(email);
            };
            timer.Start();
        }

        void StartPipeServer()
        {
            pipeThread = new Thread(PipeLoop);
            pipeThread.IsBackground = true;
            pipeThread.Start();
        }

        void PipeLoop()
        {
            while (running)
            {
                try
                {
                    using (var server = new NamedPipeServerStream(
                        pipeName,
                        PipeDirection.In,
                        1,
                        PipeTransmissionMode.Byte,
                        PipeOptions.Asynchronous))
                    {
                        server.WaitForConnection();

                        using (var sr = new StreamReader(server))
                        {
                            string email = sr.ReadLine();
                            if (!string.IsNullOrEmpty(email))
                            {
                                string captured = email;
                                invoker.BeginInvoke(new Action(delegate { HandleEmail(captured); }));
                            }
                        }
                    }
                }
                catch (ObjectDisposedException) { break; }
                catch (ThreadAbortException) { break; }
                catch (InvalidOperationException)
                {
                    if (!running) break;
                    Thread.Sleep(200);
                }
                catch
                {
                    Thread.Sleep(200);
                }
            }
        }

        void HandleEmail(string email)
        {
            try { Clipboard.SetText(email); } catch { }

            if (currentToast != null && !currentToast.IsDisposed && currentToast.Visible)
            {
                currentToast.ReplaceEmail(email);
                return;
            }

            if (currentToast != null && !currentToast.IsDisposed)
                currentToast.Close();

            currentToast = new ToastForm(email);
            currentToast.FormClosed += delegate { currentToast = null; };
            currentToast.Show();
        }

        public void Dispose()
        {
            running = false;

            if (currentToast != null && !currentToast.IsDisposed)
                currentToast.Close();

            if (invoker != null && !invoker.IsDisposed)
                invoker.Dispose();
        }
    }

    static class AutoStartRegistration
    {
        const string StartupRunKey = @"Software\Microsoft\Windows\CurrentVersion\Run";
        const string StartupValueName = "MailCopier";

        public static void EnsureInstalled()
        {
            try
            {
                string exePath = Assembly.GetExecutingAssembly().Location;
                string command = Quote(exePath);

                using (RegistryKey key = Registry.CurrentUser.CreateSubKey(StartupRunKey))
                {
                    if (key == null) return;

                    object currentValue = key.GetValue(StartupValueName);
                    if (!string.Equals(currentValue as string, command, StringComparison.Ordinal))
                        key.SetValue(StartupValueName, command, RegistryValueKind.String);
                }
            }
            catch { }
        }

        static string Quote(string path)
        {
            if (string.IsNullOrEmpty(path))
                return "";

            return "\"" + path + "\"";
        }
    }

    public class ToastForm : Form
    {
        System.Windows.Forms.Timer fadeTimer;
        System.Windows.Forms.Timer closeTimer;
        float opacity = 0f;
        bool fadingOut = false;
        Label titleLabel;
        Label subLabel;
        PictureBox iconBox;
        Image iconImage;

        [DllImport("dwmapi.dll", PreserveSig = false)]
        static extern void DwmSetWindowAttribute(IntPtr hwnd, int attr, ref int attrValue, int attrSize);

        public ToastForm(string email)
        {
            InitializeComponent(email);
            PositionWindow();
            SetupTimers();
        }

        protected override bool ShowWithoutActivation
        {
            get { return true; }
        }

        protected override CreateParams CreateParams
        {
            get
            {
                CreateParams cp = base.CreateParams;
                cp.ExStyle |= 0x00000080;
                cp.ExStyle |= 0x08000000;
                return cp;
            }
        }

        public void ReplaceEmail(string newEmail)
        {
            subLabel.Text = ShortEmail(newEmail);
            fadingOut = false;
            opacity = 1f;
            Opacity = 1f;

            fadeTimer.Stop();
            closeTimer.Stop();
            closeTimer.Interval = 1300;
            closeTimer.Start();
        }

        void InitializeComponent(string email)
        {
            FormBorderStyle = FormBorderStyle.None;
            ShowInTaskbar = false;
            TopMost = true;
            StartPosition = FormStartPosition.Manual;
            Size = new Size(364, 96);
            Opacity = 0;
            BackColor = Color.FromArgb(18, 18, 18);
            DoubleBuffered = true;
            Region = new Region(RoundedRect(new Rectangle(0, 0, 364, 96), 16));

            try
            {
                int pref = 2;
                DwmSetWindowAttribute(Handle, 33, ref pref, sizeof(int));
            }
            catch { }

            string installDir = Path.GetDirectoryName(Assembly.GetExecutingAssembly().Location);
            string icoPath = Path.Combine(installDir, "icon.ico");
            if (File.Exists(icoPath))
            {
                try { Icon = new Icon(icoPath); } catch { }
            }

            iconBox = new PictureBox();
            iconBox.Location = new Point(16, 16);
            iconBox.Size = new Size(56, 56);
            iconBox.SizeMode = PictureBoxSizeMode.Zoom;
            iconBox.BackColor = Color.Transparent;

            string pngPath = Path.Combine(installDir, "icon.png");
            if (File.Exists(pngPath))
            {
                try
                {
                    iconImage = Image.FromFile(pngPath);
                    iconBox.Image = iconImage;
                }
                catch { }
            }

            titleLabel = new Label();
            titleLabel.Font = new Font("Segoe UI Semibold", 10f, FontStyle.Bold);
            titleLabel.ForeColor = Color.FromArgb(0, 210, 130);
            titleLabel.Location = new Point(86, 14);
            titleLabel.Size = new Size(258, 24);
            titleLabel.Text = "Copiado al portapapeles";
            titleLabel.TextAlign = ContentAlignment.MiddleLeft;

            subLabel = new Label();
            subLabel.Location = new Point(86, 40);
            subLabel.Size = new Size(258, 40);
            subLabel.Text = ShortEmail(email);
            subLabel.TextAlign = ContentAlignment.MiddleLeft;
            subLabel.Font = new Font("Consolas", 8.8f);
            subLabel.ForeColor = Color.White;

            Controls.Add(iconBox);
            Controls.Add(titleLabel);
            Controls.Add(subLabel);
        }

        string ShortEmail(string email)
        {
            if (string.IsNullOrEmpty(email))
                return "";

            return email.Length > 40 ? email.Substring(0, 37) + "..." : email;
        }

        GraphicsPath RoundedRect(Rectangle bounds, int radius)
        {
            int d = radius * 2;
            var path = new GraphicsPath();
            path.AddArc(bounds.X, bounds.Y, d, d, 180, 90);
            path.AddArc(bounds.Right - d, bounds.Y, d, d, 270, 90);
            path.AddArc(bounds.Right - d, bounds.Bottom - d, d, d, 0, 90);
            path.AddArc(bounds.X, bounds.Bottom - d, d, d, 90, 90);
            path.CloseFigure();
            return path;
        }

        void PositionWindow()
        {
            Rectangle wa = Screen.PrimaryScreen.WorkingArea;
            Location = new Point(wa.Right - Width - 16, wa.Bottom - Height - 16);
        }

        void SetupTimers()
        {
            fadeTimer = new System.Windows.Forms.Timer { Interval = 15 };
            fadeTimer.Tick += OnFadeTick;
            fadeTimer.Start();

            closeTimer = new System.Windows.Forms.Timer { Interval = 1300 };
            closeTimer.Tick += delegate
            {
                closeTimer.Stop();
                StartFadeOut();
            };
            closeTimer.Start();
        }

        public void StartFadeOut()
        {
            if (!fadingOut)
            {
                fadingOut = true;
                if (!fadeTimer.Enabled)
                    fadeTimer.Start();
            }
        }

        void OnFadeTick(object sender, EventArgs e)
        {
            if (!fadingOut)
            {
                opacity = Math.Min(1f, opacity + 0.10f);
                Opacity = opacity;
                if (opacity >= 1f)
                    fadeTimer.Stop();
            }
            else
            {
                opacity = Math.Max(0f, opacity - 0.08f);
                Opacity = opacity;
                if (opacity <= 0f)
                    Close();
            }
        }

        protected override void OnPaint(PaintEventArgs e)
        {
            base.OnPaint(e);

            e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
            using (GraphicsPath borderPath = RoundedRect(new Rectangle(0, 0, Width - 1, Height - 1), 16))
            using (var borderPen = new Pen(Color.FromArgb(52, 0, 210, 130), 1f))
            {
                e.Graphics.DrawPath(borderPen, borderPath);
            }
        }

        protected override void OnControlAdded(ControlEventArgs e)
        {
            base.OnControlAdded(e);
            e.Control.Click += delegate { StartFadeOut(); };
            e.Control.MouseEnter += delegate { closeTimer.Stop(); };
            e.Control.MouseLeave += delegate
            {
                if (!fadingOut)
                {
                    closeTimer.Interval = 1600;
                    closeTimer.Start();
                }
            };
        }

        protected override void OnMouseClick(MouseEventArgs e)
        {
            base.OnMouseClick(e);
            StartFadeOut();
        }

        protected override void OnMouseEnter(EventArgs e)
        {
            base.OnMouseEnter(e);
            closeTimer.Stop();
        }

        protected override void OnMouseLeave(EventArgs e)
        {
            base.OnMouseLeave(e);
            if (!fadingOut)
            {
                closeTimer.Interval = 1600;
                closeTimer.Start();
            }
        }

        protected override void OnFormClosed(FormClosedEventArgs e)
        {
            if (fadeTimer != null)
            {
                fadeTimer.Stop();
                fadeTimer.Dispose();
            }

            if (closeTimer != null)
            {
                closeTimer.Stop();
                closeTimer.Dispose();
            }

            if (iconImage != null)
                iconImage.Dispose();

            base.OnFormClosed(e);
        }
    }
}
