import { useQuery } from '@tanstack/react-query'
import { z } from 'zod'
import { apiRequest } from '@/shared/api/client'

const healthSchema = z.object({ status: z.literal('ok') })

export function useApiReadiness() {
  return useQuery({
    queryKey: ['system', 'health', 'ready'],
    queryFn: () => apiRequest('/health/ready', healthSchema),
    retry: false,
    refetchInterval: 30_000,
  })
}
