import QRCode from 'qrcode'
import { useEffect, useState } from 'react'
import { Skeleton } from '@/components/ui/skeleton'

/**
 * QR de un texto (la URI `otpauth://` de la 2FA), generado en el navegador: el secreto
 * no sale hacia ningún servicio externo. Se dibuja como SVG (sin canvas), con su
 * propio fondo blanco para que las cámaras lo lean también en modo oscuro.
 */
export function QrCode({ value, label }: { value: string; label: string }) {
  const [src, setSrc] = useState<string | null>(null)

  useEffect(() => {
    let active = true
    QRCode.toString(value, { type: 'svg', margin: 2, errorCorrectionLevel: 'M' })
      .then((svg) => {
        if (active) setSrc(`data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`)
      })
      .catch(() => {
        if (active) setSrc(null)
      })
    return () => {
      active = false
    }
  }, [value])

  if (!src) return <Skeleton className="size-48" />
  return <img src={src} alt={label} className="size-48 rounded-md border" />
}
