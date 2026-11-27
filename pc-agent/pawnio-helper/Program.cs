using System.Globalization;
using System.IO;
using System.Net;
using System.Net.Sockets;
using System.Text;
using LibreHardwareMonitor.Hardware;

/*
 * Helper leggero per temperatura CPU tramite LibreHardwareMonitor + PawnIO.
 * Viene avviato da agent.py SOLO quando l'utente abilita il toggle PawnIO
 * e si chiude immediatamente quando riceve "quit" o quando viene spento il toggle,
 * rilasciando il driver PawnIO (computer.Close()).
 */
internal static class Program
{
    private sealed class CpuVisitor : IVisitor
    {
        public void VisitComputer(IComputer computer) => computer.Traverse(this);
        public void VisitHardware(IHardware hardware)
        {
            if (hardware.HardwareType == HardwareType.Cpu)
            {
                hardware.Update();
                foreach (var sub in hardware.SubHardware)
                    sub.Accept(this);
            }
        }
        public void VisitSensor(ISensor sensor) { }
        public void VisitParameter(IParameter parameter) { }
    }

    private static float? ReadCpuTemp(Computer comp, CpuVisitor visitor)
    {
        comp.Accept(visitor);
        float? fallback = null;
        foreach (var hw in comp.Hardware)
        {
            if (hw.HardwareType != HardwareType.Cpu) continue;
            foreach (var s in hw.Sensors)
            {
                if (s.SensorType != SensorType.Temperature || !s.Value.HasValue) continue;
                float v = s.Value.Value;
                if (v <= 0f || v >= 130f) continue;
                string nm = s.Name ?? "";
                if (nm.Contains("Tctl", StringComparison.OrdinalIgnoreCase) ||
                    nm.Contains("Package", StringComparison.OrdinalIgnoreCase) ||
                    nm.Contains("Core (Tctl/Tdie)", StringComparison.OrdinalIgnoreCase) ||
                    nm.Contains("CPU", StringComparison.OrdinalIgnoreCase))
                {
                    return v;
                }
                fallback ??= v;
            }
        }
        return fallback;
    }

    public static int Main(string[] args)
    {
        int port = 8767;
        bool once = false;
        for (int i = 0; i < args.Length; i++)
        {
            if (args[i] == "--once") once = true;
            else if (args[i] == "--port" && i + 1 < args.Length && int.TryParse(args[i + 1], out int p)) port = p;
        }

        var computer = new Computer { IsCpuEnabled = true };
        var visitor = new CpuVisitor();

        try
        {
            computer.Open();
            if (once)
            {
                float? t = ReadCpuTemp(computer, visitor);
                Console.WriteLine(t.HasValue
                    ? t.Value.ToString("0.0", CultureInfo.InvariantCulture)
                    : "null");
                return t.HasValue ? 0 : 2;
            }

            using var listener = new TcpListener(IPAddress.Loopback, port);
            listener.Start();

            bool running = true;
            while (running)
            {
                using var client = listener.AcceptTcpClient();
                client.ReceiveTimeout = 5000;
                using var stream = client.GetStream();
                using var reader = new StreamReader(stream, Encoding.UTF8);
                using var writer = new StreamWriter(stream, new UTF8Encoding(false)) { AutoFlush = true };

                string? line;
                while ((line = reader.ReadLine()) != null)
                {
                    string cmd = line.Trim();
                    if (cmd == "quit")
                    {
                        writer.WriteLine("bye");
                        running = false;
                        break;
                    }
                    float? t = ReadCpuTemp(computer, visitor);
                    writer.WriteLine(t.HasValue
                        ? t.Value.ToString("0.0", CultureInfo.InvariantCulture)
                        : "null");
                }
            }
        }
        catch (Exception ex)
        {
            Console.Error.WriteLine($"[cpu_temp_helper] {ex.Message}");
            return 1;
        }
        finally
        {
            try { computer.Close(); } catch { }
        }
        return 0;
    }
}
